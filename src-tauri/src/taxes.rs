use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, SqlitePool};
use tauri::State;

use crate::json_sql::{object, push_bind, response, set_column_names};

const TAX_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "code",
    "identifier",
    "name",
    "type",
    "value",
    "transferred",
    "withheld",
    "created_at",
    "updated_at",
    "synced_at",
];

#[derive(FromRow)]
struct TaxRow {
    id: String,
    id_company: String,
    code: Option<String>,
    identifier: String,
    name: Option<String>,
    r#type: String,
    value: Option<f64>,
    transferred: i64,
    withheld: i64,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
}

impl TaxRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id,
            "id_company": self.id_company,
            "code": self.code,
            "identifier": self.identifier,
            "name": self.name,
            "type": self.r#type,
            "value": self.value,
            "transferred": self.transferred == 1,
            "withheld": self.withheld == 1,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
        })
    }
}

#[tauri::command]
pub async fn get_taxes(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_taxes_record(pool.inner()).await)
}

async fn get_taxes_record(pool: &SqlitePool) -> Value {
    match sqlx::query_as::<_, TaxRow>(
        "SELECT id, id_company, code, identifier, name, type, CAST(value AS REAL) AS value, \
         transferred, withheld, created_at, updated_at, synced_at \
         FROM taxes ORDER BY code ASC",
    )
    .fetch_all(pool)
    .await
    {
        Ok(taxes) => response(
            true,
            "Impuestos encontrados",
            Value::Array(taxes.into_iter().map(TaxRow::into_json).collect()),
        ),
        Err(error) => response(
            false,
            "Error al obtener los impuestos",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn create_tax(data: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(create_tax_record(pool.inner(), data).await)
}

async fn create_tax_record(pool: &SqlitePool, data: Value) -> Value {
    let data = match object(data) {
        Ok(data) => data,
        Err(error) => return error,
    };
    let fields = tax_fields(&data);
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO taxes (");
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
        Ok(result) => response(true, "Impuesto creado", json!([result.last_insert_rowid()])),
        Err(error) => response(
            false,
            "Error al crear el impuesto",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn delete_tax(id: String, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(delete_tax_record(pool.inner(), id).await)
}

async fn delete_tax_record(pool: &SqlitePool, id: String) -> Value {
    match sqlx::query("DELETE FROM taxes WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
    {
        Ok(result) => response(true, "Impuesto eliminado", json!(result.rows_affected())),
        Err(error) => response(
            false,
            "Error al eliminar el impuesto",
            json!(error.to_string()),
        ),
    }
}

fn tax_fields(data: &Map<String, Value>) -> Vec<(&'static str, Value)> {
    TAX_FIELDS
        .iter()
        .filter_map(|field| data.get(*field).map(|value| (*field, value.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::json;

    use super::{create_tax_record, delete_tax_record, get_taxes_record};

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-taxes-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn taxes_keep_sorting_boolean_normalization_and_crud_response() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let created = create_tax_record(
                &pool,
                json!({
                    "id_company": "00000000-0000-4000-8000-000000000021",
                    "code": "999",
                    "identifier": "TAURI-TEST-TAX",
                    "name": "Impuesto de prueba",
                    "type": "tasa",
                    "value": 3.25,
                    "transferred": true,
                    "withheld": false
                }),
            )
            .await;
            assert_eq!(created["success"], true);

            let id: String = sqlx::query_scalar("SELECT id FROM taxes WHERE identifier = ?")
                .bind("TAURI-TEST-TAX")
                .fetch_one(&pool)
                .await?;
            let listed = get_taxes_record(&pool).await;
            assert!(listed["response"].is_array(), "tax query failed: {listed}");
            let tax = listed["response"]
                .as_array()
                .unwrap()
                .iter()
                .find(|tax| tax["identifier"] == "TAURI-TEST-TAX")
                .expect("tax should be listed");
            assert_eq!(tax["transferred"], true);
            assert_eq!(tax["withheld"], false);

            let deleted = delete_tax_record(&pool, id).await;
            assert_eq!(deleted["success"], true);
            assert_eq!(deleted["response"], 1);
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("tax operations should preserve normalization and response shape");
    }
}
