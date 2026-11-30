use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, Row, SqlitePool};
use tauri::State;

use crate::json_sql::{push_bind, response, set_column_names};

const ORDER_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "id_branch",
    "id_provider",
    "id_seller",
    "status",
    "notes",
    "ordered_at",
    "received_at",
    "created_at",
    "updated_at",
    "synced_at",
];
const ITEM_FIELDS: &[&str] = &[
    "id",
    "id_purchase_order",
    "id_product",
    "quantity_ordered",
    "quantity_received",
    "incidence",
    "note",
    "created_at",
    "updated_at",
    "synced_at",
];

#[derive(FromRow)]
struct PurchaseOrderRow {
    id: String,
    id_company: String,
    id_branch: String,
    id_provider: String,
    id_seller: String,
    status: Option<String>,
    notes: Option<String>,
    ordered_at: Option<String>,
    received_at: Option<String>,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
    provider_name: Option<String>,
    seller_name: Option<String>,
}

impl PurchaseOrderRow {
    fn into_json(self, items: Vec<Value>) -> Value {
        json!({
            "id": self.id,
            "id_company": self.id_company,
            "id_branch": self.id_branch,
            "id_provider": self.id_provider,
            "id_seller": self.id_seller,
            "status": self.status,
            "notes": self.notes,
            "ordered_at": self.ordered_at,
            "received_at": self.received_at,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
            "items": items,
            "provider_name": self.provider_name.unwrap_or_else(|| "Proveedor no encontrado".into()),
            "seller_name": self.seller_name.unwrap_or_else(|| "Vendedor no encontrado".into()),
        })
    }
}

#[tauri::command]
pub async fn get_purchase_orders(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_purchase_orders_record(pool.inner()).await)
}

async fn get_purchase_orders_record(pool: &SqlitePool) -> Value {
    let sql =
        "SELECT purchase_orders.*, providers.name AS provider_name, sellers.name AS seller_name \
               FROM purchase_orders \
               LEFT JOIN providers ON providers.id = purchase_orders.id_provider \
               LEFT JOIN sellers ON sellers.id = purchase_orders.id_seller \
               ORDER BY purchase_orders.created_at DESC";
    let orders = match sqlx::query_as::<_, PurchaseOrderRow>(sql)
        .fetch_all(pool)
        .await
    {
        Ok(orders) => orders,
        Err(error) => {
            return response(
                false,
                "Error al obtener las órdenes de compra",
                json!(error.to_string()),
            )
        }
    };
    let mut result = Vec::with_capacity(orders.len());
    for order in orders {
        let items =
            match sqlx::query("SELECT * FROM purchase_order_items WHERE id_purchase_order = ?")
                .bind(&order.id)
                .fetch_all(pool)
                .await
            {
                Ok(rows) => rows
                    .iter()
                    .map(|row| row_to_json(row, ITEM_FIELDS))
                    .collect(),
                Err(error) => {
                    return response(
                        false,
                        "Error al obtener las órdenes de compra",
                        json!(error.to_string()),
                    )
                }
            };
        result.push(order.into_json(items));
    }
    response(
        true,
        if result.is_empty() {
            "Órdenes de compra no encontradas"
        } else {
            "Órdenes de compra encontradas"
        },
        Value::Array(result),
    )
}

#[tauri::command]
pub async fn create_purchase_order(
    payload: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_purchase_order_record(pool.inner(), payload).await)
}

async fn create_purchase_order_record(pool: &SqlitePool, payload: Value) -> Value {
    let Some(payload) = payload.as_object() else {
        return response(
            false,
            "Error al crear la orden de compra",
            json!("Payload inválido"),
        );
    };
    let Some(mut order) = payload
        .get("purchaseOrder")
        .and_then(Value::as_object)
        .cloned()
    else {
        return response(
            false,
            "Error al crear la orden de compra",
            json!("Falta purchaseOrder"),
        );
    };
    let items = payload
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let sent = order.get("status").and_then(Value::as_str) == Some("sent");
    order.insert("synced_at".into(), Value::Null);
    if !sent {
        order.insert("ordered_at".into(), Value::Null);
    }
    let fields = fields_for(&order, ORDER_FIELDS);
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al crear la orden de compra",
                json!(error.to_string()),
            )
        }
    };
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO purchase_orders (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    push_values(&mut query, &fields);
    query.push(") RETURNING id");
    let order_id: String = match query
        .build_query_scalar()
        .fetch_one(&mut *transaction)
        .await
    {
        Ok(id) => id,
        Err(error) => {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al crear la orden de compra",
                json!(error.to_string()),
            );
        }
    };
    if sent {
        if let Err(error) =
            sqlx::query("UPDATE purchase_orders SET ordered_at = CURRENT_TIMESTAMP WHERE id = ?")
                .bind(&order_id)
                .execute(&mut *transaction)
                .await
        {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al crear la orden de compra",
                json!(error.to_string()),
            );
        }
    }
    for item in items {
        let Some(mut item) = item.as_object().cloned() else {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al crear la orden de compra",
                json!("Item inválido"),
            );
        };
        item.insert("id_purchase_order".into(), json!(order_id));
        let fields = fields_for(&item, ITEM_FIELDS);
        if let Err(error) = insert_item(&mut transaction, &fields).await {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al crear la orden de compra",
                json!(error.to_string()),
            );
        }
    }
    if let Err(error) = transaction.commit().await {
        return response(
            false,
            "Error al crear la orden de compra",
            json!(error.to_string()),
        );
    }
    response(true, "Orden de compra creada", json!({ "id": order_id }))
}

#[tauri::command]
pub async fn update_purchase_order(
    payload: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_purchase_order_record(pool.inner(), payload).await)
}

async fn update_purchase_order_record(pool: &SqlitePool, payload: Value) -> Value {
    let Some(id) = payload.get("id").and_then(Value::as_str) else {
        return response(
            false,
            "Error al actualizar la orden de compra",
            json!("Falta el id"),
        );
    };
    let Some(order_input) = payload
        .get("purchaseOrder")
        .and_then(Value::as_object)
        .cloned()
    else {
        return response(
            false,
            "Error al actualizar la orden de compra",
            json!("Falta purchaseOrder"),
        );
    };
    let mut order = order_input.clone();
    order.insert("updated_at".into(), json!("CURRENT_TIMESTAMP"));
    order.insert("synced_at".into(), Value::Null);
    let fields: Vec<_> = fields_for(&order, ORDER_FIELDS)
        .into_iter()
        .filter(|(field, _)| !matches!(*field, "id" | "created_at"))
        .collect();
    let mut query = QueryBuilder::<Sqlite>::new("UPDATE purchase_orders SET ");
    push_assignments(&mut query, &fields);
    query.push(" WHERE id = ");
    query.push_bind(id);
    match query.build().execute(pool).await {
        Ok(result) if result.rows_affected() > 0 => {
            let mut result = json!({ "id": id });
            if let Some(fields) = result.as_object_mut() {
                for (key, value) in order_input {
                    fields.insert(key, value);
                }
            }
            response(true, "Orden de compra actualizada", result)
        }
        Ok(_) => response(false, "Orden de compra no encontrada", Value::Null),
        Err(error) => response(
            false,
            "Error al actualizar la orden de compra",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_purchase_order_status(
    payload: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_purchase_order_status_record(pool.inner(), payload).await)
}

async fn update_purchase_order_status_record(pool: &SqlitePool, payload: Value) -> Value {
    let Some(id) = payload.get("id").and_then(Value::as_str) else {
        return response(
            false,
            "Error al actualizar el estado de la orden de compra",
            json!("Falta el id"),
        );
    };
    let Some(status) = payload.get("status").and_then(Value::as_str) else {
        return response(
            false,
            "Error al actualizar el estado de la orden de compra",
            json!("Falta el estado"),
        );
    };
    let sql = match status {
        "sent" => "UPDATE purchase_orders SET status = ?, ordered_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP, synced_at = NULL WHERE id = ?",
        "received" => "UPDATE purchase_orders SET status = ?, received_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP, synced_at = NULL WHERE id = ?",
        _ => "UPDATE purchase_orders SET status = ?, updated_at = CURRENT_TIMESTAMP, synced_at = NULL WHERE id = ?",
    };
    match sqlx::query(sql).bind(status).bind(id).execute(pool).await {
        Ok(result) if result.rows_affected() > 0 => response(
            true,
            "Estado de orden de compra actualizado",
            json!({ "id": id, "status": status }),
        ),
        Ok(_) => response(false, "Orden de compra no encontrada", Value::Null),
        Err(error) => response(
            false,
            "Error al actualizar el estado de la orden de compra",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_purchase_order_item(
    payload: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_purchase_order_item_record(pool.inner(), payload).await)
}

async fn update_purchase_order_item_record(pool: &SqlitePool, payload: Value) -> Value {
    let Some(id) = payload.get("id").and_then(Value::as_str) else {
        return response(
            false,
            "Error al actualizar el item de la orden de compra",
            json!("Falta el id"),
        );
    };
    let Some(item_input) = payload
        .get("purchaseOrderItem")
        .and_then(Value::as_object)
        .cloned()
    else {
        return response(
            false,
            "Error al actualizar el item de la orden de compra",
            json!("Falta purchaseOrderItem"),
        );
    };
    let mut item = item_input.clone();
    item.insert("updated_at".into(), json!("CURRENT_TIMESTAMP"));
    item.insert("synced_at".into(), Value::Null);
    let fields: Vec<_> = fields_for(&item, ITEM_FIELDS)
        .into_iter()
        .filter(|(field, _)| !matches!(*field, "id" | "created_at"))
        .collect();
    let mut query = QueryBuilder::<Sqlite>::new("UPDATE purchase_order_items SET ");
    push_assignments(&mut query, &fields);
    query.push(" WHERE id = ");
    query.push_bind(id);
    match query.build().execute(pool).await {
        Ok(result) if result.rows_affected() > 0 => {
            let mut result = json!({ "id": id });
            if let Some(fields) = result.as_object_mut() {
                for (key, value) in item_input {
                    fields.insert(key, value);
                }
            }
            response(true, "Item de orden de compra actualizado", result)
        }
        Ok(_) => response(false, "Item de orden de compra no encontrado", Value::Null),
        Err(error) => response(
            false,
            "Error al actualizar el item de la orden de compra",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_purchase_order_items(
    items: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_purchase_order_items_record(pool.inner(), items).await)
}

async fn update_purchase_order_items_record(pool: &SqlitePool, items: Value) -> Value {
    let Some(items) = items.as_array() else {
        return response(
            false,
            "Error al actualizar los items de la orden de compra",
            json!("Se esperaba una lista"),
        );
    };
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al actualizar los items de la orden de compra",
                json!(error.to_string()),
            )
        }
    };
    for item in items {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al actualizar los items de la orden de compra",
                json!("Falta id"),
            );
        };
        let fields = ["quantity_received", "incidence", "note"]
            .iter()
            .filter_map(|field| item.get(*field).map(|value| (*field, value.clone())))
            .collect::<Vec<_>>();
        let mut query = QueryBuilder::<Sqlite>::new("UPDATE purchase_order_items SET ");
        push_assignments(&mut query, &fields);
        if !fields.is_empty() {
            query.push(", ");
        }
        query
            .push("updated_at = CURRENT_TIMESTAMP, synced_at = NULL WHERE id = ")
            .push_bind(id);
        if let Err(error) = query.build().execute(&mut *transaction).await {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al actualizar los items de la orden de compra",
                json!(error.to_string()),
            );
        }
    }
    match transaction.commit().await {
        Ok(()) => response(
            true,
            "Items de orden de compra actualizados",
            Value::Array(items.clone()),
        ),
        Err(error) => response(
            false,
            "Error al actualizar los items de la orden de compra",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_purchase_order_draft_items(
    params: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_purchase_order_draft_items_record(pool.inner(), params).await)
}

async fn update_purchase_order_draft_items_record(pool: &SqlitePool, params: Value) -> Value {
    let Some(order_id) = params.get("purchaseOrderId").and_then(Value::as_str) else {
        return response(
            false,
            "Error al eliminar los items de la orden de compra",
            json!("Falta purchaseOrderId"),
        );
    };
    let items = params
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al eliminar los items de la orden de compra",
                json!(error.to_string()),
            )
        }
    };
    if let Err(error) = sqlx::query("DELETE FROM purchase_order_items WHERE id_purchase_order = ?")
        .bind(order_id)
        .execute(&mut *transaction)
        .await
    {
        let _ = transaction.rollback().await;
        return response(
            false,
            "Error al eliminar los items de la orden de compra",
            json!(error.to_string()),
        );
    }
    for item in &items {
        let Some(mut item) = item.as_object().cloned() else {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al eliminar los items de la orden de compra",
                json!("Item inválido"),
            );
        };
        item.insert("id_purchase_order".into(), json!(order_id));
        let fields = fields_for(&item, ITEM_FIELDS);
        if let Err(error) = insert_item(&mut transaction, &fields).await {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al eliminar los items de la orden de compra",
                json!(error.to_string()),
            );
        }
    }
    match transaction.commit().await {
        Ok(()) => response(true, "Items de orden de compra actualizados", json!(items)),
        Err(error) => response(
            false,
            "Error al eliminar los items de la orden de compra",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_purchase_order(
    id: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(delete_purchase_order_record(pool.inner(), id).await)
}

async fn delete_purchase_order_record(pool: &SqlitePool, id: String) -> Value {
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al eliminar la orden de compra",
                json!(error.to_string()),
            )
        }
    };
    if let Err(error) = sqlx::query("DELETE FROM purchase_order_items WHERE id_purchase_order = ?")
        .bind(&id)
        .execute(&mut *transaction)
        .await
    {
        let _ = transaction.rollback().await;
        return response(
            false,
            "Error al eliminar los items de la orden de compra",
            json!(error.to_string()),
        );
    }
    let deleted = sqlx::query("DELETE FROM purchase_orders WHERE id = ?")
        .bind(&id)
        .execute(&mut *transaction)
        .await;
    match deleted {
        Ok(result) if result.rows_affected() > 0 => match transaction.commit().await {
            Ok(()) => response(true, "Orden de compra eliminada", json!({ "id": id })),
            Err(error) => response(
                false,
                "Error al eliminar la orden de compra",
                json!(error.to_string()),
            ),
        },
        Ok(_) => {
            let _ = transaction.rollback().await;
            response(false, "Orden de compra no encontrada", Value::Null)
        }
        Err(error) => {
            let _ = transaction.rollback().await;
            response(
                false,
                "Error al eliminar la orden de compra",
                json!(error.to_string()),
            )
        }
    }
}

async fn insert_item(
    transaction: &mut sqlx::Transaction<'_, Sqlite>,
    fields: &[(&str, Value)],
) -> Result<(), sqlx::Error> {
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO purchase_order_items (");
    set_column_names(&mut query, fields);
    query.push(") VALUES (");
    push_values(&mut query, fields);
    query.push(")");
    query.build().execute(&mut **transaction).await?;
    Ok(())
}

fn fields_for<'a>(
    data: &'a Map<String, Value>,
    allowed: &[&'static str],
) -> Vec<(&'static str, Value)> {
    allowed
        .iter()
        .filter_map(|field| data.get(*field).map(|value| (*field, value.clone())))
        .collect()
}

fn push_values(query: &mut QueryBuilder<'_, Sqlite>, fields: &[(&str, Value)]) {
    for (index, (_, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        push_bind(query, value);
    }
}

fn push_assignments(query: &mut QueryBuilder<'_, Sqlite>, fields: &[(&str, Value)]) {
    for (index, (field, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        query.push(*field).push(" = ");
        if *field == "updated_at" && value.as_str() == Some("CURRENT_TIMESTAMP") {
            query.push("CURRENT_TIMESTAMP");
        } else {
            push_bind(query, value);
        }
    }
}

fn row_to_json(row: &sqlx::sqlite::SqliteRow, columns: &[&str]) -> Value {
    let mut result = Map::new();
    for column in columns {
        let value = row.try_get::<Option<String>, _>(*column).map_or_else(
            |_| {
                row.try_get::<Option<i64>, _>(*column)
                    .map_or(Value::Null, |value| {
                        value.map_or(Value::Null, |value| json!(value))
                    })
            },
            |value| value.map_or(Value::Null, |value| json!(value)),
        );
        result.insert((*column).to_owned(), value);
    }
    Value::Object(result)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::json;

    use super::{
        create_purchase_order_record, delete_purchase_order_record, get_purchase_orders_record,
        update_purchase_order_draft_items_record, update_purchase_order_item_record,
        update_purchase_order_items_record, update_purchase_order_record,
        update_purchase_order_status_record,
    };

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-purchase-orders-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn purchase_orders_keep_items_and_status_transitions_transactional() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let company = "00000000-0000-4000-8000-000000000101";
            let branch = "00000000-0000-4000-8000-000000000102";
            let provider = "00000000-0000-4000-8000-000000000103";
            let seller = "00000000-0000-4000-8000-000000000104";
            let product = "00000000-0000-4000-8000-000000000105";
            let created = create_purchase_order_record(
                &pool,
                json!({
                    "purchaseOrder": {
                        "id_company": company,
                        "id_branch": branch,
                        "id_provider": provider,
                        "id_seller": seller,
                        "status": "draft",
                        "notes": "TAURI-PO-TEST"
                    },
                    "items": [{
                        "id_product": product,
                        "quantity_ordered": 10,
                        "quantity_received": 0,
                        "incidence": "",
                        "note": "primero"
                    }]
                }),
            )
            .await;
            assert_eq!(created["success"], true, "create order: {created}");
            let order_id = created["response"]["id"].as_str().unwrap().to_owned();
            let item_id: String = sqlx::query_scalar(
                "SELECT id FROM purchase_order_items WHERE id_purchase_order = ?",
            )
            .bind(&order_id)
            .fetch_one(&pool)
            .await?;
            let listed = get_purchase_orders_record(&pool).await;
            assert_eq!(listed["response"][0]["items"].as_array().unwrap().len(), 1);

            let updated_order = update_purchase_order_record(
                &pool,
                json!({ "id": order_id, "purchaseOrder": { "notes": "actualizada" } }),
            )
            .await;
            assert_eq!(updated_order["success"], true);
            assert_eq!(updated_order["response"]["notes"], "actualizada");
            assert!(updated_order["response"].get("synced_at").is_none());
            assert_eq!(
                update_purchase_order_status_record(
                    &pool,
                    json!({ "id": order_id, "status": "sent" })
                )
                .await["success"],
                true
            );
            let ordered_at: Option<String> =
                sqlx::query_scalar("SELECT ordered_at FROM purchase_orders WHERE id = ?")
                    .bind(&order_id)
                    .fetch_one(&pool)
                    .await?;
            assert!(ordered_at.is_some());

            let updated_item = update_purchase_order_item_record(
                &pool,
                json!({ "id": item_id, "purchaseOrderItem": { "quantity_received": 4, "incidence": "faltante" } }),
            )
            .await;
            assert_eq!(updated_item["success"], true);
            assert_eq!(updated_item["response"]["quantity_received"], 4);
            assert_eq!(update_purchase_order_items_record(&pool, json!([
                { "id": item_id, "quantity_received": 8, "incidence": "", "note": "actualizado" }
            ])).await["success"], true);
            assert_eq!(update_purchase_order_draft_items_record(&pool, json!({
                "purchaseOrderId": order_id,
                "items": [{ "id_product": product, "quantity_ordered": 5, "quantity_received": 0, "incidence": "", "note": "reemplazo" }]
            })).await["success"], true);
            assert_eq!(
                delete_purchase_order_record(&pool, order_id.clone()).await["success"],
                true
            );
            assert!(get_purchase_orders_record(&pool).await["response"]
                .as_array()
                .unwrap()
                .is_empty());
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("purchase orders should preserve item lifecycle and response contracts");
    }
}
