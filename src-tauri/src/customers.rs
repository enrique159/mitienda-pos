use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, SqlitePool};
use tauri::State;

use crate::json_sql::{object, push_bind, response, set_column_names};

const CUSTOMER_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "name",
    "rfc",
    "email",
    "phone",
    "address",
    "has_credit",
    "credit_limit",
    "payment_due_date",
    "status",
    "created_at",
    "updated_at",
    "synced_at",
];

#[derive(FromRow)]
struct CustomerRow {
    id: String,
    id_company: String,
    name: String,
    rfc: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    address: Option<String>,
    has_credit: i64,
    credit_limit: Option<i64>,
    payment_due_date: Option<String>,
    status: String,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
    used_credit: Option<i64>,
}

impl CustomerRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id,
            "id_company": self.id_company,
            "name": self.name,
            "rfc": self.rfc,
            "email": self.email,
            "phone": self.phone,
            "address": self.address,
            "has_credit": self.has_credit != 0,
            "credit_limit": self.credit_limit.unwrap_or(0),
            "used_credit": if self.has_credit != 0 { self.used_credit.unwrap_or(0) } else { 0 },
            "payment_due_date": self.payment_due_date,
            "status": self.status,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
        })
    }
}

#[tauri::command]
pub async fn get_customers(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_customers_record(pool.inner()).await)
}

async fn get_customers_record(pool: &SqlitePool) -> Value {
    let result = sqlx::query_as::<_, CustomerRow>(
        "SELECT customers.*, COALESCE(credit.used_credit, 0) AS used_credit \
         FROM customers \
         LEFT JOIN ( \
             SELECT id_customer, SUM(balance_due) AS used_credit \
             FROM sales \
             WHERE status IN ('pending', 'partially_paid') AND on_trust = 1 \
               AND id_customer IS NOT NULL \
             GROUP BY id_customer \
         ) AS credit ON credit.id_customer = customers.id \
         ORDER BY customers.created_at DESC",
    )
    .fetch_all(pool)
    .await;

    match result {
        Ok(customers) => response(
            true,
            "Clientes encontrados",
            Value::Array(customers.into_iter().map(CustomerRow::into_json).collect()),
        ),
        Err(error) => response(
            false,
            "Error al traer los clientes",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn create_customer(data: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(create_customer_record(pool.inner(), data).await)
}

async fn create_customer_record(pool: &SqlitePool, data: Value) -> Value {
    let data = match object(data) {
        Ok(data) => data,
        Err(error) => return error,
    };
    let fields = customer_fields(&data);
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO customers (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    for (index, (_, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        push_bind(&mut query, value);
    }
    query.push(")");

    match query.build().execute(pool).await {
        Ok(result) => response(true, "Cliente creado", json!([result.last_insert_rowid()])),
        Err(error) => response(false, "Error al crear el cliente", json!(error.to_string())),
    }
}

#[tauri::command]
pub async fn update_customer(data: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(update_customer_record(pool.inner(), data).await)
}

async fn update_customer_record(pool: &SqlitePool, data: Value) -> Value {
    let data = match object(data) {
        Ok(data) => data,
        Err(error) => return error,
    };
    let Some(id) = data.get("id") else {
        return response(
            false,
            "Error al actualizar el cliente",
            json!("Falta el id"),
        );
    };
    let fields: Vec<_> = customer_fields(&data)
        .into_iter()
        .filter(|(field, _)| !matches!(*field, "created_at" | "updated_at" | "synced_at"))
        .collect();

    let mut query = QueryBuilder::<Sqlite>::new("UPDATE customers SET ");
    for (index, (field, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        query.push(*field).push(" = ");
        push_bind(&mut query, value);
    }
    if !fields.is_empty() {
        query.push(", ");
    }
    query.push("updated_at = CURRENT_TIMESTAMP, synced_at = NULL WHERE id = ");
    push_bind(&mut query, id);

    match query.build().execute(pool).await {
        Ok(result) => response(true, "Cliente actualizado", json!(result.rows_affected())),
        Err(error) => response(
            false,
            "Error al actualizar el cliente",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_customer(
    customer_id: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(delete_customer_record(pool.inner(), customer_id).await)
}

async fn delete_customer_record(pool: &SqlitePool, customer_id: String) -> Value {
    match sqlx::query("DELETE FROM customers WHERE id = ?")
        .bind(customer_id)
        .execute(pool)
        .await
    {
        Ok(result) => response(true, "Cliente eliminado", json!(result.rows_affected())),
        Err(error) => response(
            false,
            "Error al eliminar el cliente",
            json!(error.to_string()),
        ),
    }
}

fn customer_fields(customer: &Map<String, Value>) -> Vec<(&'static str, Value)> {
    CUSTOMER_FIELDS
        .iter()
        .filter_map(|field| customer.get(*field).map(|value| (*field, value.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::json;

    use super::{
        create_customer_record, delete_customer_record, get_customers_record,
        update_customer_record,
    };

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-customers-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn customer_credit_and_crud_match_the_legacy_contract() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let customer_id = "00000000-0000-4000-8000-000000000052";
            sqlx::query(
                "INSERT INTO customers (id, id_company, name, has_credit) VALUES (?, ?, ?, 1)",
            )
            .bind(customer_id)
            .bind("00000000-0000-4000-8000-000000000001")
            .bind("TAURI-CUSTOMER-TEST")
            .execute(&pool)
            .await?;
            sqlx::query(
                "INSERT INTO sales (id_company, id_branch, id_seller, id_cash_register, id_customer, \
                 folio, total, balance_due, on_trust, status) \
                 VALUES (?, ?, ?, ?, ?, ?, 10000, 2500, 1, 'pending')",
            )
            .bind("00000000-0000-4000-8000-000000000001")
            .bind("00000000-0000-4000-8000-000000000002")
            .bind("00000000-0000-4000-8000-000000000053")
            .bind("00000000-0000-4000-8000-000000000054")
            .bind(customer_id)
            .bind("TAURI-CUSTOMER-CREDIT-TEST")
            .execute(&pool)
            .await?;
            let listed = get_customers_record(&pool).await;
            let customer = listed["response"]
                .as_array()
                .unwrap()
                .iter()
                .find(|customer| customer["id"] == customer_id)
                .expect("customer should be listed");
            assert_eq!(customer["has_credit"], true);
            assert_eq!(customer["used_credit"], 2500);

            let created = create_customer_record(
                &pool,
                json!({
                    "id_company": "00000000-0000-4000-8000-000000000001",
                    "name": "TAURI-CUSTOMER-CREATE",
                    "has_credit": false
                }),
            )
            .await;
            assert_eq!(created["success"], true);
            let id: String = sqlx::query_scalar("SELECT id FROM customers WHERE name = ?")
                .bind("TAURI-CUSTOMER-CREATE")
                .fetch_one(&pool)
                .await?;
            let updated = update_customer_record(
                &pool,
                json!({
                    "id": id,
                    "id_company": "00000000-0000-4000-8000-000000000001",
                    "name": "TAURI-CUSTOMER-UPDATED",
                    "has_credit": true,
                    "credit_limit": 50000
                }),
            )
            .await;
            assert_eq!(updated["response"], 1);
            assert_eq!(delete_customer_record(&pool, id).await["response"], 1);
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("customer CRUD should preserve credit calculations and response shape");
    }
}
