use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, SqlitePool};
use tauri::State;

use crate::json_sql::{is_truthy, object, push_bind, response, set_column_names};

const DISCOUNT_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "id_branch",
    "description",
    "type",
    "value",
    "condition_quantity",
    "discount_for_one",
    "start_date",
    "end_date",
    "schedule",
    "status",
    "created_at",
    "updated_at",
    "synced_at",
];

#[derive(FromRow)]
struct DiscountRow {
    id: String,
    id_company: String,
    id_branch: String,
    description: Option<String>,
    r#type: String,
    value: f64,
    condition_quantity: Option<i64>,
    discount_for_one: i64,
    start_date: String,
    end_date: Option<String>,
    schedule: Option<String>,
    status: String,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
}

impl DiscountRow {
    fn into_json(self, normalize: bool) -> Value {
        let schedule = if normalize {
            self.schedule
                .as_deref()
                .filter(|value| !value.is_empty())
                .map(|value| serde_json::from_str(value).unwrap_or_else(|_| json!(value)))
                .unwrap_or_else(|| json!([]))
        } else {
            json!(self.schedule)
        };
        let discount_for_one = if normalize {
            json!(self.discount_for_one == 1)
        } else {
            json!(self.discount_for_one)
        };

        json!({
            "id": self.id,
            "id_company": self.id_company,
            "id_branch": self.id_branch,
            "description": self.description,
            "type": self.r#type,
            "value": self.value,
            "condition_quantity": self.condition_quantity,
            "discount_for_one": discount_for_one,
            "start_date": self.start_date,
            "end_date": self.end_date,
            "schedule": schedule,
            "status": self.status,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
        })
    }
}

#[derive(FromRow)]
struct DiscountProductRow {
    id_product: String,
}

#[tauri::command]
pub async fn get_discounts(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_discounts_record(pool.inner(), false).await)
}

#[tauri::command]
pub async fn get_active_discounts(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_discounts_record(pool.inner(), true).await)
}

async fn get_discounts_record(pool: &SqlitePool, active_only: bool) -> Value {
    let sql = if active_only {
        "SELECT * FROM discounts WHERE status = 'active'"
    } else {
        "SELECT * FROM discounts"
    };
    match sqlx::query_as::<_, DiscountRow>(sql).fetch_all(pool).await {
        Ok(discounts) if active_only && discounts.is_empty() => {
            response(false, "Descuentos no encontrados", json!([]))
        }
        Ok(discounts) => response(
            true,
            "Descuentos encontrados",
            Value::Array(
                discounts
                    .into_iter()
                    .map(|discount| discount.into_json(true))
                    .collect(),
            ),
        ),
        Err(error) => response(
            false,
            "Error al traer los descuentos",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn create_discount(
    discount: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_discount_record(pool.inner(), discount).await)
}

async fn create_discount_record(pool: &SqlitePool, discount: Value) -> Value {
    let mut discount = match object(discount) {
        Ok(discount) => discount,
        Err(error) => return error,
    };
    prepare_discount(&mut discount);
    let fields = discount_fields(&discount);
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO discounts (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    for (index, (_, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        push_bind(&mut query, value);
    }
    query.push(") RETURNING *");

    match query
        .build_query_as::<DiscountRow>()
        .fetch_optional(pool)
        .await
    {
        Ok(Some(discount)) => {
            response(true, "Descuento creado", json!([discount.into_json(false)]))
        }
        Ok(None) => response(false, "Descuento no creado", Value::Null),
        Err(error) => response(
            false,
            "Error al crear el descuento",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_discount(
    discount: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_discount_record(pool.inner(), discount).await)
}

async fn update_discount_record(pool: &SqlitePool, discount: Value) -> Value {
    let mut discount = match object(discount) {
        Ok(discount) => discount,
        Err(error) => return error,
    };
    let Some(id) = discount.get("id").cloned() else {
        return response(
            false,
            "Error al actualizar el descuento",
            json!("Falta el id"),
        );
    };
    prepare_discount(&mut discount);
    let fields: Vec<_> = discount_fields(&discount)
        .into_iter()
        .filter(|(field, _)| *field != "created_at")
        .collect();
    let mut query = QueryBuilder::<Sqlite>::new("UPDATE discounts SET ");
    for (index, (field, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        query.push(*field).push(" = ");
        push_bind(&mut query, value);
    }
    query.push(" WHERE id = ");
    push_bind(&mut query, &id);

    match query.build().execute(pool).await {
        Ok(result) => response(true, "Descuento actualizado", json!(result.rows_affected())),
        Err(error) => response(
            false,
            "Error al actualizar el descuento",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_discount(
    discount_id: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(delete_discount_record(pool.inner(), discount_id).await)
}

async fn delete_discount_record(pool: &SqlitePool, discount_id: String) -> Value {
    match sqlx::query("DELETE FROM discounts WHERE id = ?")
        .bind(discount_id)
        .execute(pool)
        .await
    {
        Ok(result) => response(true, "Descuento eliminado", json!(result.rows_affected())),
        Err(error) => response(
            false,
            "Error al eliminar el descuento",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_discount_products(
    discount_id: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(get_discount_products_record(pool.inner(), discount_id).await)
}

async fn get_discount_products_record(pool: &SqlitePool, discount_id: String) -> Value {
    match sqlx::query_as::<_, DiscountProductRow>(
        "SELECT id_product FROM products_discounts WHERE id_discount = ?",
    )
    .bind(discount_id)
    .fetch_all(pool)
    .await
    {
        Ok(products) => response(
            true,
            "Descuento encontrados",
            json!(products
                .into_iter()
                .map(|product| json!({ "id_product": product.id_product }))
                .collect::<Vec<_>>()),
        ),
        Err(error) => response(
            false,
            "Error al traer los descuentos",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn create_discount_product(
    discount_id: String,
    products_id: Vec<String>,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_discount_product_record(pool.inner(), discount_id, products_id).await)
}

async fn create_discount_product_record(
    pool: &SqlitePool,
    discount_id: String,
    products_id: Vec<String>,
) -> Value {
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al asociar el descuento a productos",
                json!(error.to_string()),
            )
        }
    };

    if let Err(error) = sqlx::query("DELETE FROM products_discounts WHERE id_discount = ?")
        .bind(&discount_id)
        .execute(&mut *transaction)
        .await
    {
        let _ = transaction.rollback().await;
        return response(
            false,
            "Error al asociar el descuento a productos",
            json!(error.to_string()),
        );
    }

    for product_id in products_id {
        if let Err(error) =
            sqlx::query("INSERT INTO products_discounts (id_discount, id_product) VALUES (?, ?)")
                .bind(&discount_id)
                .bind(product_id)
                .execute(&mut *transaction)
                .await
        {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al asociar el descuento a productos",
                json!(error.to_string()),
            );
        }
    }

    match transaction.commit().await {
        Ok(()) => response(true, "Descuento asociado a productos", Value::Null),
        Err(error) => response(
            false,
            "Error al asociar el descuento a productos",
            json!(error.to_string()),
        ),
    }
}

fn discount_fields(discount: &Map<String, Value>) -> Vec<(&'static str, Value)> {
    DISCOUNT_FIELDS
        .iter()
        .filter_map(|field| discount.get(*field).map(|value| (*field, value.clone())))
        .collect()
}

fn prepare_discount(discount: &mut Map<String, Value>) {
    let schedule = discount
        .get("schedule")
        .and_then(Value::as_array)
        .filter(|schedule| !schedule.is_empty())
        .map(|schedule| Value::String(serde_json::to_string(schedule).unwrap_or_default()))
        .unwrap_or(Value::Null);
    discount.insert("schedule".into(), schedule);

    if let Some(start_date) = discount.get_mut("start_date") {
        normalize_date(start_date);
    }
    if let Some(end_date) = discount.get_mut("end_date") {
        if is_truthy(end_date) {
            normalize_date(end_date);
        }
    }
}

fn normalize_date(value: &mut Value) {
    if let Some(date) = value.as_str() {
        if date.len() >= 10 {
            *value = Value::String(date[..10].to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::json;

    use super::{
        create_discount_product_record, create_discount_record, delete_discount_record,
        get_discount_products_record, get_discounts_record, update_discount_record,
    };

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-discounts-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn discounts_decode_dates_and_schedule_and_replace_product_associations() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let created = create_discount_record(
                &pool,
                json!({
                    "id_company": "00000000-0000-4000-8000-000000000041",
                    "id_branch": "00000000-0000-4000-8000-000000000042",
                    "description": "TAURI-DISCOUNT-TEST",
                    "type": "percentage",
                    "value": 10,
                    "condition_quantity": 2,
                    "discount_for_one": true,
                    "start_date": "2026-06-01T00:00:00.000Z",
                    "end_date": "2026-06-30T00:00:00.000Z",
                    "schedule": [{"day": "monday", "start_time": "09:00", "end_time": "17:00"}],
                    "status": "active"
                }),
            )
            .await;
            assert_eq!(created["success"], true);
            let created_row = &created["response"][0];
            assert!(created_row["schedule"].is_string());
            let id = created_row["id"].as_str().unwrap().to_owned();

            let listed = get_discounts_record(&pool, false).await;
            let discount = listed["response"]
                .as_array()
                .unwrap()
                .iter()
                .find(|discount| discount["id"] == id)
                .expect("discount should be listed");
            assert_eq!(discount["discount_for_one"], true);
            assert_eq!(discount["start_date"], "2026-06-01");
            assert_eq!(discount["schedule"][0]["day"], "monday");

            let associations = create_discount_product_record(
                &pool,
                id.clone(),
                vec![
                    "00000000-0000-4000-8000-000000000043".into(),
                    "00000000-0000-4000-8000-000000000044".into(),
                ],
            )
            .await;
            assert_eq!(associations["success"], true);
            assert_eq!(
                get_discount_products_record(&pool, id.clone()).await["response"]
                    .as_array()
                    .unwrap()
                    .len(),
                2
            );

            let updated = update_discount_record(
                &pool,
                json!({
                    "id": id,
                    "id_company": "00000000-0000-4000-8000-000000000041",
                    "id_branch": "00000000-0000-4000-8000-000000000042",
                    "description": "Descuento actualizado",
                    "type": "amount",
                    "value": 25,
                    "condition_quantity": null,
                    "discount_for_one": false,
                    "start_date": "2026-06-02",
                    "end_date": null,
                    "schedule": null,
                    "status": "inactive"
                }),
            )
            .await;
            assert_eq!(updated["success"], true);
            assert_eq!(updated["response"], 1);

            let deleted = delete_discount_record(
                &pool,
                sqlx::query_scalar("SELECT id FROM discounts WHERE description = ?")
                    .bind("Descuento actualizado")
                    .fetch_one(&pool)
                    .await?,
            )
            .await;
            assert_eq!(deleted["success"], true);
            assert_eq!(deleted["response"], 1);
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("discount CRUD and associations should be transactional");
    }
}
