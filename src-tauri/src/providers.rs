use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, SqlitePool};
use tauri::State;

use crate::json_sql::{object, push_bind, response, set_column_names};

const PROVIDER_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "name",
    "contact_name",
    "email",
    "phone",
    "address",
    "website",
    "tax_id",
    "notes",
    "status",
    "created_at",
    "updated_at",
    "synced_at",
];

#[derive(FromRow)]
struct ProviderRow {
    id: String,
    id_company: String,
    name: String,
    contact_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    address: Option<String>,
    website: Option<String>,
    tax_id: Option<String>,
    notes: Option<String>,
    status: String,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
}

impl From<ProviderRow> for Value {
    fn from(provider: ProviderRow) -> Self {
        json!({
            "id": provider.id,
            "id_company": provider.id_company,
            "name": provider.name,
            "contact_name": provider.contact_name,
            "email": provider.email,
            "phone": provider.phone,
            "address": provider.address,
            "website": provider.website,
            "tax_id": provider.tax_id,
            "notes": provider.notes,
            "status": provider.status,
            "created_at": provider.created_at,
            "updated_at": provider.updated_at,
            "synced_at": provider.synced_at,
        })
    }
}

#[tauri::command]
pub async fn get_providers(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_providers_record(pool.inner()).await)
}

async fn get_providers_record(pool: &SqlitePool) -> Value {
    match sqlx::query_as::<_, ProviderRow>("SELECT * FROM providers")
        .fetch_all(pool)
        .await
    {
        Ok(providers) if providers.is_empty() => {
            response(true, "Proveedores no encontrados", json!([]))
        }
        Ok(providers) => response(
            true,
            "Proveedores encontrados",
            Value::Array(providers.into_iter().map(Value::from).collect()),
        ),
        Err(error) => response(
            false,
            "Error al traer los proveedores",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_provider_by_id(id: String, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_provider_by_id_record(pool.inner(), id).await)
}

async fn get_provider_by_id_record(pool: &SqlitePool, id: String) -> Value {
    match sqlx::query_as::<_, ProviderRow>("SELECT * FROM providers WHERE id = ? LIMIT 1")
        .bind(id)
        .fetch_optional(pool)
        .await
    {
        Ok(Some(provider)) => response(true, "Proveedor encontrado", Value::from(provider)),
        Ok(None) => response(false, "Proveedor no encontrado", Value::Null),
        Err(error) => response(
            false,
            "Error al traer el proveedor",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn create_provider(
    provider: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_provider_record(pool.inner(), provider).await)
}

async fn create_provider_record(pool: &SqlitePool, provider: Value) -> Value {
    let provider = match object(provider) {
        Ok(provider) => provider,
        Err(error) => return error,
    };
    let fields = provider_fields(&provider);
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO providers (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    for (index, (_, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        push_bind(&mut query, value);
    }
    query.push(") RETURNING *");

    match query.build_query_as::<ProviderRow>().fetch_one(pool).await {
        Ok(provider) => response(
            true,
            "Proveedor creado exitosamente",
            json!([Value::from(provider)]),
        ),
        Err(error) => response(
            false,
            "Error al crear el proveedor",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_provider(data: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(update_provider_record(pool.inner(), data).await)
}

async fn update_provider_record(pool: &SqlitePool, data: Value) -> Value {
    let data = match object(data) {
        Ok(data) => data,
        Err(error) => return error,
    };
    let Some(id) = data.get("id") else {
        return response(
            false,
            "Error al actualizar el proveedor",
            json!("Falta el id"),
        );
    };
    let fields: Vec<_> = provider_fields(&data)
        .into_iter()
        .filter(|(field, _)| {
            *field != "created_at" && *field != "updated_at" && *field != "synced_at"
        })
        .collect();

    let mut query = QueryBuilder::<Sqlite>::new("UPDATE providers SET ");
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
    query.push(" RETURNING *");

    match query.build_query_as::<ProviderRow>().fetch_all(pool).await {
        Ok(providers) => response(
            true,
            "Proveedor actualizado exitosamente",
            Value::Array(providers.into_iter().map(Value::from).collect()),
        ),
        Err(error) => response(
            false,
            "Error al actualizar el proveedor",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_provider(id: String, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(delete_provider_record(pool.inner(), id).await)
}

async fn delete_provider_record(pool: &SqlitePool, id: String) -> Value {
    match sqlx::query("DELETE FROM providers WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
    {
        Ok(result) => response(
            true,
            "Proveedor eliminado exitosamente",
            json!(result.rows_affected()),
        ),
        Err(error) => response(
            false,
            "Error al eliminar el proveedor",
            json!(error.to_string()),
        ),
    }
}

fn provider_fields(provider: &Map<String, Value>) -> Vec<(&'static str, Value)> {
    PROVIDER_FIELDS
        .iter()
        .filter_map(|field| provider.get(*field).map(|value| (*field, value.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::json;

    use super::{
        create_provider_record, delete_provider_record, get_provider_by_id_record,
        get_providers_record, update_provider_record,
    };

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-providers-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn providers_support_search_and_crud_with_returning_rows() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let created = create_provider_record(
                &pool,
                json!({
                    "id_company": "00000000-0000-4000-8000-000000000031",
                    "name": "TAURI-PROVIDER-TEST",
                    "email": "before@example.test"
                }),
            )
            .await;
            assert_eq!(created["success"], true);

            let id: String = sqlx::query_scalar("SELECT id FROM providers WHERE name = ?")
                .bind("TAURI-PROVIDER-TEST")
                .fetch_one(&pool)
                .await?;
            assert_eq!(
                get_provider_by_id_record(&pool, id.clone()).await["success"],
                true
            );
            assert!(get_providers_record(&pool).await["response"]
                .as_array()
                .unwrap()
                .iter()
                .any(|provider| provider["id"] == id));

            let updated = update_provider_record(
                &pool,
                json!({
                    "id": id,
                    "id_company": "00000000-0000-4000-8000-000000000031",
                    "name": "TAURI-PROVIDER-UPDATED",
                    "email": "after@example.test"
                }),
            )
            .await;
            assert_eq!(updated["success"], true);
            assert_eq!(updated["response"][0]["name"], "TAURI-PROVIDER-UPDATED");

            let deleted = delete_provider_record(&pool, id).await;
            assert_eq!(deleted["success"], true);
            assert_eq!(deleted["response"], 1);
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("provider operations should preserve the legacy payloads");
    }
}
