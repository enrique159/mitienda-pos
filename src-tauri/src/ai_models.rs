use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, SqlitePool};
use tauri::State;

use crate::json_sql::{object, push_bind, response};

const MODEL_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "name",
    "model",
    "api_key",
    "status",
    "default",
    "created_at",
    "updated_at",
    "synced_at",
];

#[derive(FromRow)]
struct AiModelRow {
    id: String,
    id_company: String,
    name: String,
    model: String,
    api_key: String,
    status: String,
    is_default: i64,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
}

impl AiModelRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id,
            "id_company": self.id_company,
            "name": self.name,
            "model": self.model,
            "api_key": self.api_key,
            "status": self.status,
            "default": self.is_default != 0,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
        })
    }
}

const SELECT_MODEL: &str = "SELECT id, id_company, name, model, api_key, status, \
                            \"default\" AS is_default, created_at, updated_at, synced_at \
                            FROM ai_models";

#[tauri::command]
pub async fn get_ai_models(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_ai_models_record(pool.inner()).await)
}

async fn get_ai_models_record(pool: &SqlitePool) -> Value {
    match sqlx::query_as::<_, AiModelRow>(&format!("{SELECT_MODEL} ORDER BY created_at DESC"))
        .fetch_all(pool)
        .await
    {
        Ok(models) => response(
            true,
            if models.is_empty() {
                "Modelos de IA no encontrados"
            } else {
                "Modelos de IA encontrados"
            },
            Value::Array(models.into_iter().map(AiModelRow::into_json).collect()),
        ),
        Err(error) => response(
            false,
            "Error al obtener los modelos de IA",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_ai_model_by_id(id: String, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_ai_model_by_id_record(pool.inner(), id).await)
}

async fn get_ai_model_by_id_record(pool: &SqlitePool, id: String) -> Value {
    match sqlx::query_as::<_, AiModelRow>(&format!("{SELECT_MODEL} WHERE id = ? LIMIT 1"))
        .bind(id)
        .fetch_optional(pool)
        .await
    {
        Ok(Some(model)) => response(true, "Modelo de IA encontrado", model.into_json()),
        Ok(None) => response(false, "Modelo de IA no encontrado", Value::Null),
        Err(error) => response(
            false,
            "Error al obtener el modelo de IA",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn create_ai_model(
    ai_model: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_ai_model_record(pool.inner(), ai_model).await)
}

async fn create_ai_model_record(pool: &SqlitePool, ai_model: Value) -> Value {
    let mut ai_model = match object(ai_model) {
        Ok(model) => model,
        Err(error) => return error,
    };
    let mut response_model = ai_model.clone();
    ai_model.insert("synced_at".into(), Value::Null);
    let fields = model_fields(&ai_model);
    let is_default = ai_model
        .get("default")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al crear el modelo de IA",
                json!(error.to_string()),
            )
        }
    };
    if is_default {
        let company_id = ai_model
            .get("id_company")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if let Err(error) = sqlx::query("UPDATE ai_models SET \"default\" = 0, updated_at = CURRENT_TIMESTAMP WHERE id_company = ? AND \"default\" = 1")
            .bind(company_id)
            .execute(&mut *transaction)
            .await
        {
            let _ = transaction.rollback().await;
            return response(false, "Error al crear el modelo de IA", json!(error.to_string()));
        }
    }
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO ai_models (");
    push_model_columns(&mut query, &fields);
    query.push(") VALUES (");
    push_model_values(&mut query, &fields);
    query.push(") RETURNING id");
    let id: String = match query
        .build_query_scalar()
        .fetch_one(&mut *transaction)
        .await
    {
        Ok(id) => id,
        Err(error) => {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al crear el modelo de IA",
                json!(error.to_string()),
            );
        }
    };
    if let Err(error) = transaction.commit().await {
        return response(
            false,
            "Error al crear el modelo de IA",
            json!(error.to_string()),
        );
    }
    response_model.insert("id".into(), json!(id));
    if !response_model.contains_key("default") {
        response_model.insert("default".into(), json!(false));
    }
    response(
        true,
        "Modelo de IA creado",
        normalize_payload(response_model),
    )
}

#[tauri::command]
pub async fn update_ai_model(payload: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(update_ai_model_record(pool.inner(), payload).await)
}

async fn update_ai_model_record(pool: &SqlitePool, payload: Value) -> Value {
    let Some(payload) = payload.as_object() else {
        return response(
            false,
            "Error al actualizar el modelo de IA",
            json!("Payload inválido"),
        );
    };
    let Some(id) = payload.get("id").and_then(Value::as_str) else {
        return response(
            false,
            "Error al actualizar el modelo de IA",
            json!("Falta el id"),
        );
    };
    let Some(mut model) = payload.get("aiModel").and_then(Value::as_object).cloned() else {
        return response(
            false,
            "Error al actualizar el modelo de IA",
            json!("Falta aiModel"),
        );
    };
    let response_fields = model.clone();
    model.insert(
        "updated_at".into(),
        Value::String("CURRENT_TIMESTAMP".into()),
    );
    model.insert("synced_at".into(), Value::Null);
    let is_default = model
        .get("default")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let fields: Vec<_> = model_fields(&model)
        .into_iter()
        .filter(|(field, _)| *field != "id" && *field != "created_at")
        .collect();
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al actualizar el modelo de IA",
                json!(error.to_string()),
            )
        }
    };
    if is_default {
        if let Some(company_id) = model.get("id_company").and_then(Value::as_str) {
            if let Err(error) = sqlx::query("UPDATE ai_models SET \"default\" = 0, updated_at = CURRENT_TIMESTAMP WHERE id_company = ? AND \"default\" = 1")
                .bind(company_id)
                .execute(&mut *transaction)
                .await
            {
                let _ = transaction.rollback().await;
                return response(false, "Error al actualizar el modelo de IA", json!(error.to_string()));
            }
        }
    }
    let mut query = QueryBuilder::<Sqlite>::new("UPDATE ai_models SET ");
    push_model_assignments(&mut query, &fields);
    query.push(" WHERE id = ");
    push_bind(&mut query, &json!(id));
    let updated = query.build().execute(&mut *transaction).await;
    let updated = match updated {
        Ok(result) => result.rows_affected() > 0,
        Err(error) => {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al actualizar el modelo de IA",
                json!(error.to_string()),
            );
        }
    };
    if let Err(error) = transaction.commit().await {
        return response(
            false,
            "Error al actualizar el modelo de IA",
            json!(error.to_string()),
        );
    }
    if !updated {
        return response(false, "Modelo de IA no encontrado", Value::Null);
    }
    let mut response_model = response_fields;
    response_model.insert("id".into(), json!(id));
    response(
        true,
        "Modelo de IA actualizado",
        normalize_payload(response_model),
    )
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_ai_model(id: String, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(delete_ai_model_record(pool.inner(), id).await)
}

async fn delete_ai_model_record(pool: &SqlitePool, id: String) -> Value {
    let model = sqlx::query_as::<_, AiModelRow>(&format!("{SELECT_MODEL} WHERE id = ? LIMIT 1"))
        .bind(&id)
        .fetch_optional(pool)
        .await;
    match model {
        Ok(None) => response(false, "Modelo de IA no encontrado", Value::Null),
        Err(error) => response(
            false,
            "Error al eliminar el modelo de IA",
            json!(error.to_string()),
        ),
        Ok(Some(model)) if model.is_default != 0 => response(
            false,
            "No se puede eliminar el modelo predeterminado",
            Value::Null,
        ),
        Ok(Some(_)) => match sqlx::query("DELETE FROM ai_models WHERE id = ?")
            .bind(&id)
            .execute(pool)
            .await
        {
            Ok(result) if result.rows_affected() > 0 => {
                response(true, "Modelo de IA eliminado", json!({ "id": id }))
            }
            Ok(_) => response(false, "Modelo de IA no encontrado", Value::Null),
            Err(error) => response(
                false,
                "Error al eliminar el modelo de IA",
                json!(error.to_string()),
            ),
        },
    }
}

#[tauri::command]
pub async fn update_ai_model_status(
    payload: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_ai_model_status_record(pool.inner(), payload).await)
}

async fn update_ai_model_status_record(pool: &SqlitePool, payload: Value) -> Value {
    let Some(id) = payload.get("id").and_then(Value::as_str) else {
        return response(
            false,
            "Error al actualizar el estado del modelo de IA",
            json!("Falta el id"),
        );
    };
    let Some(status) = payload.get("status").and_then(Value::as_str) else {
        return response(
            false,
            "Error al actualizar el estado del modelo de IA",
            json!("Falta el estado"),
        );
    };
    match sqlx::query("UPDATE ai_models SET status = ?, updated_at = CURRENT_TIMESTAMP, synced_at = NULL WHERE id = ?")
        .bind(status)
        .bind(id)
        .execute(pool)
        .await
    {
        Ok(result) if result.rows_affected() > 0 => response(true, "Estado del modelo de IA actualizado", json!({ "id": id, "status": status })),
        Ok(_) => response(false, "Modelo de IA no encontrado", Value::Null),
        Err(error) => response(false, "Error al actualizar el estado del modelo de IA", json!(error.to_string())),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_default_ai_model(
    payload: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(set_default_ai_model_record(pool.inner(), payload).await)
}

async fn set_default_ai_model_record(pool: &SqlitePool, payload: Value) -> Value {
    let Some(id) = payload.get("id").and_then(Value::as_str) else {
        return response(
            false,
            "Error al establecer el modelo de IA como predeterminado",
            json!("Falta el id"),
        );
    };
    let Some(company_id) = payload.get("companyId").and_then(Value::as_str) else {
        return response(
            false,
            "Error al establecer el modelo de IA como predeterminado",
            json!("Falta companyId"),
        );
    };
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al establecer el modelo de IA como predeterminado",
                json!(error.to_string()),
            )
        }
    };
    if let Err(error) = sqlx::query("UPDATE ai_models SET \"default\" = 0, updated_at = CURRENT_TIMESTAMP WHERE id_company = ? AND \"default\" = 1")
        .bind(company_id)
        .execute(&mut *transaction)
        .await
    {
        let _ = transaction.rollback().await;
        return response(false, "Error al establecer el modelo de IA como predeterminado", json!(error.to_string()));
    }
    match sqlx::query("UPDATE ai_models SET \"default\" = 1, updated_at = CURRENT_TIMESTAMP, synced_at = NULL WHERE id = ?")
        .bind(id)
        .execute(&mut *transaction)
        .await
    {
        Ok(result) if result.rows_affected() > 0 => {
            if let Err(error) = transaction.commit().await {
                return response(false, "Error al establecer el modelo de IA como predeterminado", json!(error.to_string()));
            }
            response(true, "Modelo de IA establecido como predeterminado", json!({ "id": id }))
        }
        Ok(_) => {
            let _ = transaction.rollback().await;
            response(false, "Modelo de IA no encontrado", Value::Null)
        }
        Err(error) => {
            let _ = transaction.rollback().await;
            response(false, "Error al establecer el modelo de IA como predeterminado", json!(error.to_string()))
        }
    }
}

fn model_fields(model: &Map<String, Value>) -> Vec<(&'static str, Value)> {
    MODEL_FIELDS
        .iter()
        .filter_map(|field| model.get(*field).map(|value| (*field, value.clone())))
        .collect()
}

fn push_model_columns(query: &mut QueryBuilder<'_, Sqlite>, fields: &[(&str, Value)]) {
    for (index, (field, _)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        if *field == "default" {
            query.push("\"default\"");
        } else {
            query.push(*field);
        }
    }
}

fn push_model_values(query: &mut QueryBuilder<'_, Sqlite>, fields: &[(&str, Value)]) {
    for (index, (_, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        push_bind(query, value);
    }
}

fn push_model_assignments(query: &mut QueryBuilder<'_, Sqlite>, fields: &[(&str, Value)]) {
    for (index, (field, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        if *field == "default" {
            query.push("\"default\"");
        } else {
            query.push(*field);
        }
        query.push(" = ");
        if *field == "updated_at" && value.as_str() == Some("CURRENT_TIMESTAMP") {
            query.push("CURRENT_TIMESTAMP");
        } else {
            push_bind(query, value);
        }
    }
}

fn normalize_payload(mut model: Map<String, Value>) -> Value {
    if let Some(value) = model.get_mut("default") {
        if let Some(number) = value.as_i64() {
            *value = json!(number != 0);
        }
    }
    Value::Object(model)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::json;

    use super::{
        create_ai_model_record, delete_ai_model_record, get_ai_model_by_id_record,
        get_ai_models_record, set_default_ai_model_record, update_ai_model_record,
        update_ai_model_status_record,
    };

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-ai-models-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn ai_models_normalize_defaults_and_protect_default_model() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let company_id = "00000000-0000-4000-8000-000000000091";
            let first = create_ai_model_record(
                &pool,
                json!({
                    "id_company": company_id,
                    "name": "openai",
                    "model": "gpt-test",
                    "api_key": "secret-a",
                    "status": "active",
                    "default": true
                }),
            )
            .await;
            assert_eq!(first["success"], true, "create first: {first}");
            assert_eq!(first["response"]["default"], true);
            let first_id = first["response"]["id"].as_str().unwrap().to_owned();

            let second = create_ai_model_record(
                &pool,
                json!({
                    "id_company": company_id,
                    "name": "gemini",
                    "model": "gemini-test",
                    "api_key": "secret-b",
                    "status": "active",
                    "default": true
                }),
            )
            .await;
            assert_eq!(second["success"], true, "create second: {second}");
            let second_id = second["response"]["id"].as_str().unwrap().to_owned();
            let models = get_ai_models_record(&pool).await;
            assert_eq!(models["response"].as_array().unwrap().len(), 2);
            assert_eq!(
                get_ai_model_by_id_record(&pool, first_id.clone()).await["response"]["default"],
                false
            );

            let updated = update_ai_model_record(
                &pool,
                json!({ "id": first_id, "aiModel": { "model": "gpt-updated", "default": true, "id_company": company_id } }),
            )
            .await;
            assert_eq!(updated["success"], true, "update: {updated}");
            assert_eq!(updated["response"]["model"], "gpt-updated");
            assert!(updated["response"].get("synced_at").is_none());
            assert_eq!(
                set_default_ai_model_record(
                    &pool,
                    json!({ "id": second_id, "companyId": company_id })
                )
                .await["success"],
                true
            );
            assert_eq!(
                update_ai_model_status_record(
                    &pool,
                    json!({ "id": second_id, "status": "inactive" })
                )
                .await["success"],
                true
            );
            assert_eq!(
                delete_ai_model_record(&pool, second_id.clone()).await["message"],
                "No se puede eliminar el modelo predeterminado"
            );
            assert_eq!(
                set_default_ai_model_record(
                    &pool,
                    json!({ "id": first_id, "companyId": company_id })
                )
                .await["success"],
                true
            );
            assert_eq!(
                delete_ai_model_record(&pool, second_id).await["success"],
                true
            );
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("AI model actions should preserve default uniqueness and legacy responses");
    }
}
