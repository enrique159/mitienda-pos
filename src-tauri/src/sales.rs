use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, Row, SqlitePool};
use tauri::State;

use crate::json_sql::{push_bind, response, set_column_names};

const SALE_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "id_branch",
    "id_seller",
    "id_cash_register",
    "id_customer",
    "folio",
    "subtotal",
    "total",
    "amount_paid",
    "balance_due",
    "discount",
    "tax",
    "on_trust",
    "due_date",
    "status",
    "customer_notes",
    "cancellation_reason",
    "is_ticket_printed",
    "created_at",
    "updated_at",
    "synced_at",
];
const DETAIL_FIELDS: &[&str] = &[
    "id",
    "id_sale",
    "id_product",
    "product_name",
    "quantity",
    "selling_price",
    "tax_amount",
    "taxes",
    "discount",
    "total",
    "profit",
    "created_at",
    "synced_at",
];
const PAYMENT_FIELDS: &[&str] = &[
    "id",
    "id_sale",
    "payment_method",
    "amount",
    "change",
    "created_at",
    "synced_at",
];

#[derive(FromRow)]
struct SaleRow {
    id: String,
    id_company: String,
    id_branch: String,
    id_seller: String,
    id_cash_register: String,
    id_customer: Option<String>,
    folio: String,
    subtotal: i64,
    total: i64,
    amount_paid: i64,
    balance_due: i64,
    discount: i64,
    tax: i64,
    on_trust: i64,
    due_date: Option<String>,
    status: String,
    customer_notes: Option<String>,
    cancellation_reason: Option<String>,
    is_ticket_printed: i64,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
    seller_name: Option<String>,
}

impl SaleRow {
    fn into_json(self, details: Vec<Value>, payments: Vec<Value>) -> Value {
        json!({
            "id": self.id,
            "id_company": self.id_company,
            "id_branch": self.id_branch,
            "id_seller": self.id_seller,
            "id_cash_register": self.id_cash_register,
            "id_customer": self.id_customer,
            "folio": self.folio,
            "subtotal": self.subtotal,
            "total": self.total,
            "amount_paid": self.amount_paid,
            "balance_due": self.balance_due,
            "discount": self.discount,
            "tax": self.tax,
            "on_trust": self.on_trust != 0,
            "due_date": self.due_date,
            "status": self.status,
            "customer_notes": self.customer_notes,
            "cancellation_reason": self.cancellation_reason,
            "is_ticket_printed": self.is_ticket_printed != 0,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
            "details": details,
            "payments": payments,
            "seller_name": self.seller_name,
        })
    }
}

#[tauri::command]
pub async fn create_sale(payload: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(create_sale_record(pool.inner(), payload).await)
}

async fn create_sale_record(pool: &SqlitePool, payload: Value) -> Value {
    let Some(payload) = payload.as_object() else {
        return response(false, "Error al crear la venta", json!("Payload inválido"));
    };
    let Some(sale) = payload.get("sale").and_then(Value::as_object) else {
        return response(false, "Error al crear la venta", json!("Falta la venta"));
    };
    let details = payload
        .get("details")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let payments = payload
        .get("payments")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => return response(false, "Error al crear la venta", json!(error.to_string())),
    };
    let fields = fields_for(sale, SALE_FIELDS);
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO sales (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    push_values(&mut query, &fields);
    query.push(") RETURNING id");
    let sale_id: String = match query
        .build_query_scalar()
        .fetch_one(&mut *transaction)
        .await
    {
        Ok(id) => id,
        Err(error) => {
            let _ = transaction.rollback().await;
            return response(false, "Error al crear la venta", json!(error.to_string()));
        }
    };

    for detail in details {
        let Some(mut detail) = detail.as_object().cloned() else {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al crear la venta",
                json!("Detalle de venta inválido"),
            );
        };
        detail.insert("id_sale".into(), json!(sale_id));
        let taxes = detail
            .get("taxes")
            .and_then(Value::as_array)
            .filter(|taxes| !taxes.is_empty())
            .map(|taxes| serde_json::to_string(taxes).unwrap_or_default())
            .unwrap_or_else(|| "[]".into());
        detail.insert("taxes".into(), Value::String(taxes));
        let fields = fields_for(&detail, DETAIL_FIELDS);
        let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO sale_details (");
        set_column_names(&mut query, &fields);
        query.push(") VALUES (");
        push_values(&mut query, &fields);
        query.push(")");
        if let Err(error) = query.build().execute(&mut *transaction).await {
            let _ = transaction.rollback().await;
            return response(false, "Error al crear la venta", json!(error.to_string()));
        }

        let Some(product_id) = detail.get("id_product").and_then(Value::as_str) else {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al crear la venta",
                json!("Falta el producto del detalle"),
            );
        };
        let product = sqlx::query("SELECT unlimited_stock, stock FROM products WHERE id = ?")
            .bind(product_id)
            .fetch_optional(&mut *transaction)
            .await;
        let product = match product {
            Ok(Some(product)) => product,
            Ok(None) => {
                let _ = transaction.rollback().await;
                return response(
                    false,
                    "Error al crear la venta",
                    json!("Producto no encontrado"),
                );
            }
            Err(error) => {
                let _ = transaction.rollback().await;
                return response(false, "Error al crear la venta", json!(error.to_string()));
            }
        };
        let unlimited_stock: i64 = sqlx::Row::get(&product, "unlimited_stock");
        if unlimited_stock == 0 {
            let current_stock: Option<i64> = sqlx::Row::get(&product, "stock");
            let quantity = detail.get("quantity").and_then(Value::as_i64).unwrap_or(0);
            let new_stock = current_stock.unwrap_or(0).saturating_sub(quantity).max(0);
            if let Err(error) = sqlx::query(
                "UPDATE products SET stock = ?, updated_at = CURRENT_TIMESTAMP, synced_at = NULL WHERE id = ?",
            )
            .bind(new_stock)
            .bind(product_id)
            .execute(&mut *transaction)
            .await
            {
                let _ = transaction.rollback().await;
                return response(false, "Error al crear la venta", json!(error.to_string()));
            }
        }
    }

    for payment in payments {
        let Some(mut payment) = payment.as_object().cloned() else {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al crear la venta",
                json!("Pago de venta inválido"),
            );
        };
        payment.insert("id_sale".into(), json!(sale_id));
        let fields = fields_for(&payment, PAYMENT_FIELDS);
        let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO sale_payments (");
        set_column_names(&mut query, &fields);
        query.push(") VALUES (");
        push_values(&mut query, &fields);
        query.push(")");
        if let Err(error) = query.build().execute(&mut *transaction).await {
            let _ = transaction.rollback().await;
            return response(false, "Error al crear la venta", json!(error.to_string()));
        }
    }

    match transaction.commit().await {
        Ok(()) => response(true, "Venta creada", json!({ "id": sale_id })),
        Err(error) => response(false, "Error al crear la venta", json!(error.to_string())),
    }
}

#[tauri::command]
pub async fn get_sales(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_sales_record(pool.inner(), None).await)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_sales_in_turn(
    id_cash_register: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(get_sales_record(pool.inner(), Some(id_cash_register)).await)
}

async fn get_sales_record(pool: &SqlitePool, cash_register_id: Option<String>) -> Value {
    let sql = match cash_register_id {
        Some(_) => {
            "SELECT sales.*, sellers.name AS seller_name FROM sales \
                    LEFT JOIN sellers ON sellers.id = sales.id_seller \
                    WHERE sales.id_cash_register = ? ORDER BY sales.created_at DESC"
        }
        None => {
            "SELECT sales.*, sellers.name AS seller_name FROM sales \
                 LEFT JOIN sellers ON sellers.id = sales.id_seller \
                 ORDER BY sales.created_at DESC"
        }
    };
    let query = sqlx::query_as::<_, SaleRow>(sql);
    let query = match cash_register_id.as_deref() {
        Some(id) => query.bind(id),
        None => query,
    };
    let sales = match query.fetch_all(pool).await {
        Ok(sales) => sales,
        Err(error) => {
            return response(false, "Error al traer las ventas", json!(error.to_string()))
        }
    };
    let mut result = Vec::with_capacity(sales.len());
    for sale in sales {
        let sale_id = sale.id.clone();
        let details = match sqlx::query("SELECT * FROM sale_details WHERE id_sale = ?")
            .bind(&sale_id)
            .fetch_all(pool)
            .await
        {
            Ok(rows) => rows
                .iter()
                .map(|row| row_to_json(row, DETAIL_FIELDS))
                .collect(),
            Err(error) => {
                return response(false, "Error al traer las ventas", json!(error.to_string()))
            }
        };
        let payments = match sqlx::query("SELECT * FROM sale_payments WHERE id_sale = ?")
            .bind(&sale_id)
            .fetch_all(pool)
            .await
        {
            Ok(rows) => rows
                .iter()
                .map(|row| row_to_json(row, PAYMENT_FIELDS))
                .collect(),
            Err(error) => {
                return response(false, "Error al traer las ventas", json!(error.to_string()))
            }
        };
        result.push(sale.into_json(details, payments));
    }
    response(true, "Ventas encontradas", Value::Array(result))
}

#[tauri::command]
pub async fn generate_sale_folio(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(generate_sale_folio_record(pool.inner()).await)
}

async fn generate_sale_folio_record(pool: &SqlitePool) -> Value {
    let branch_alias: Result<Option<String>, sqlx::Error> =
        sqlx::query_scalar("SELECT branch_alias FROM branches LIMIT 1")
            .fetch_optional(pool)
            .await;
    let branch_alias = match branch_alias {
        Ok(Some(alias)) => alias,
        Ok(None) => {
            return response(
                false,
                "Error al generar el folio de la venta",
                json!("Sucursal no encontrada"),
            )
        }
        Err(error) => {
            return response(
                false,
                "Error al generar el folio de la venta",
                json!(error.to_string()),
            )
        }
    };
    let today: Result<String, sqlx::Error> =
        sqlx::query_scalar("SELECT strftime('%Y%m%d', 'now', 'localtime')")
            .fetch_one(pool)
            .await;
    let today = match today {
        Ok(today) => today,
        Err(error) => {
            return response(
                false,
                "Error al generar el folio de la venta",
                json!(error.to_string()),
            )
        }
    };
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        % 1_000_000;
    response(
        true,
        "Folio generado",
        json!({ "folio": format!("{branch_alias}-{today}-{timestamp}") }),
    )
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

    use super::{create_sale_record, generate_sale_folio_record, get_sales_record};

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-sales-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn sale_creation_is_transactional_and_updates_stock_and_reads_relations() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let company = "00000000-0000-4000-8000-000000000071";
            let branch = "00000000-0000-4000-8000-000000000072";
            let seller = "00000000-0000-4000-8000-000000000073";
            let register = "00000000-0000-4000-8000-000000000074";
            let product = "00000000-0000-4000-8000-000000000075";
            let category = "00000000-0000-4000-8000-000000000076";
            let provider = "00000000-0000-4000-8000-000000000077";
            sqlx::query("INSERT INTO branches (id, id_company, branch_name, branch_alias) VALUES (?, ?, ?, ?)")
                .bind(branch)
                .bind(company)
                .bind("Sucursal prueba")
                .bind("TEST")
                .execute(&pool)
                .await?;
            sqlx::query("INSERT INTO sellers (id, id_company, name, pin) VALUES (?, ?, ?, ?)")
                .bind(seller)
                .bind(company)
                .bind("Vendedora de prueba")
                .bind("1234")
                .execute(&pool)
                .await?;
            sqlx::query(
                "INSERT INTO cash_registers (id, id_company, id_branch, id_user_opening, opening_amount) \
                 VALUES (?, ?, ?, ?, 0)",
            )
            .bind(register)
            .bind(company)
            .bind(branch)
            .bind(seller)
            .execute(&pool)
            .await?;
            sqlx::query(
                "INSERT INTO categories (id, id_company, id_branch, name) VALUES (?, ?, ?, ?)",
            )
            .bind(category)
            .bind(company)
            .bind(branch)
            .bind("Categoría venta")
            .execute(&pool)
            .await?;
            sqlx::query("INSERT INTO providers (id, id_company, name) VALUES (?, ?, ?)")
                .bind(provider)
                .bind(company)
                .bind("Proveedor venta")
                .execute(&pool)
                .await?;
            sqlx::query(
                "INSERT INTO products (id, id_company, id_category, id_provider, name, sku, unit_measurement, selling_price, stock, unlimited_stock) \
                 VALUES (?, ?, ?, ?, ?, ?, 'piece', 500, 10, 0)",
            )
            .bind(product)
            .bind(company)
            .bind(category)
            .bind(provider)
            .bind("Producto venta prueba")
            .bind("TAURI-SALE-PRODUCT")
            .execute(&pool)
            .await?;

            let created = create_sale_record(
                &pool,
                json!({
                    "sale": {
                        "id_company": company,
                        "id_branch": branch,
                        "id_seller": seller,
                        "id_cash_register": register,
                        "folio": "TAURI-SALE-TEST",
                        "subtotal": 1000,
                        "total": 1000,
                        "amount_paid": 1000,
                        "balance_due": 0,
                        "discount": 0,
                        "tax": 0,
                        "on_trust": false,
                        "status": "paid"
                    },
                    "details": [{
                        "id_product": product,
                        "product_name": "Producto venta prueba",
                        "quantity": 2,
                        "selling_price": 500,
                        "tax_amount": 0,
                        "taxes": [],
                        "discount": 0,
                        "total": 1000,
                        "profit": 300
                    }],
                    "payments": [{"payment_method": "cash", "amount": 1000, "change": 0}]
                }),
            )
            .await;
            assert_eq!(created["success"], true, "sale failed: {created}");
            let sale_id = created["response"]["id"].as_str().unwrap().to_owned();
            let stock: i64 = sqlx::query_scalar("SELECT stock FROM products WHERE id = ?")
                .bind(product)
                .fetch_one(&pool)
                .await?;
            assert_eq!(stock, 8);

            let sales = get_sales_record(&pool, Some(register.into())).await;
            assert_eq!(sales["response"][0]["id"], sale_id);
            assert_eq!(sales["response"][0]["on_trust"], false);
            assert_eq!(sales["response"][0]["details"].as_array().unwrap().len(), 1);
            assert_eq!(sales["response"][0]["payments"][0]["amount"], 1000);
            assert_eq!(sales["response"][0]["seller_name"], "Vendedora de prueba");
            assert!(generate_sale_folio_record(&pool).await["response"]["folio"]
                .as_str()
                .unwrap()
                .starts_with("TEST-"));
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("sales should save details, payments and inventory atomically");
    }
}
