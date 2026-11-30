use serde_json::{json, Map, Value};
use sqlx::{FromRow, SqlitePool};
use tauri::State;

use crate::{json_sql::response, remote};

#[derive(FromRow)]
struct ConfigurationRow {
    id: String,
    configured: i64,
    token: Option<String>,
    mode: Option<String>,
    default_printer: Option<String>,
    enable_sync: i64,
    last_sync: Option<String>,
}

impl ConfigurationRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id,
            "configured": self.configured != 0,
            "token": self.token,
            "mode": self.mode.unwrap_or_else(|| "offline".into()),
            "default_printer": self.default_printer,
            "enable_sync": self.enable_sync != 0,
            "last_sync": self.last_sync,
        })
    }
}

#[tauri::command]
pub async fn get_configuration(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_configuration_record(pool.inner()).await)
}

async fn get_configuration_record(pool: &SqlitePool) -> Value {
    match sqlx::query_as::<_, ConfigurationRow>("SELECT * FROM configuration LIMIT 1")
        .fetch_optional(pool)
        .await
    {
        Ok(Some(configuration)) => {
            response(true, "Configuración encontrada", configuration.into_json())
        }
        Ok(None) => response(false, "Configuración no encontrada", Value::Null),
        Err(error) => response(
            false,
            "Error al traer la configuración",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn initial_configuration(
    payload: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(initial_configuration_record(pool.inner(), payload).await)
}

async fn initial_configuration_record(pool: &SqlitePool, payload: Value) -> Value {
    let installed: Result<i64, sqlx::Error> =
        sqlx::query_scalar("SELECT COUNT(*) FROM configuration WHERE configured = 1")
            .fetch_one(pool)
            .await;
    match installed {
        Ok(count) if count > 0 => {
            return response(
                false,
                "La configuración inicial ya está aplicada",
                Value::Null,
            )
        }
        Err(error) => {
            return response(
                false,
                "Error en la configuración inicial",
                json!(error.to_string()),
            )
        }
        _ => {}
    }
    let fetched = match remote::post("pos/pos/install", &payload, None).await {
        Ok(value) => value,
        Err(error) => return response(false, "Error en la configuración inicial", json!(error)),
    };
    let response_body = fetched.get("data").unwrap_or(&fetched);
    let Some(initial_config) = response_body.get("initialConfig") else {
        return response(
            false,
            "Error en la configuración inicial",
            response_body.clone(),
        );
    };
    let Some(branch) = initial_config.get("branch").and_then(Value::as_object) else {
        return response(
            false,
            "Error en la configuración inicial",
            json!("La respuesta del servidor no incluye branch"),
        );
    };
    let Some(token) = response_body.get("token").and_then(Value::as_str) else {
        return response(
            false,
            "Error en la configuración inicial",
            json!("La respuesta del servidor no incluye token"),
        );
    };
    let Some(company_id) = branch.get("idCompany").and_then(Value::as_str) else {
        return response(
            false,
            "Error en la configuración inicial",
            json!("La respuesta del servidor no incluye idCompany"),
        );
    };
    let Some(branch_id) = branch.get("id").and_then(Value::as_str) else {
        return response(
            false,
            "Error en la configuración inicial",
            json!("La respuesta del servidor no incluye branch.id"),
        );
    };
    let Some(branch_name) = branch.get("branchName").and_then(Value::as_str) else {
        return response(
            false,
            "Error en la configuración inicial",
            json!("La respuesta del servidor no incluye branchName"),
        );
    };
    let Some(alias) = initial_config.get("alias").and_then(Value::as_str) else {
        return response(
            false,
            "Error en la configuración inicial",
            json!("La respuesta del servidor no incluye alias"),
        );
    };
    let configuration_id = initial_config
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let branch_payload = json!({
        "id": branch_id,
        "id_company": company_id,
        "branch_name": branch_name,
        "branch_alias": alias,
        "is_main": branch.get("isMain").cloned().unwrap_or(json!(false)),
        "pin_enabled": initial_config.get("pinEnabled").cloned().unwrap_or(json!(false)),
        "pin": initial_config.get("pin").cloned().unwrap_or(Value::Null),
        "logo": Value::Null,
        "timezone": branch.get("timezone").cloned().unwrap_or(json!("America/Mexico_City")),
    });
    let configuration = json!({
        "id": if configuration_id.is_empty() { Value::Null } else { json!(configuration_id) },
        "configured": true,
        "token": token,
        "mode": "business",
        "enable_sync": false,
        "default_printer": Value::Null,
        "last_sync": Value::Null,
    });

    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error en la configuración inicial",
                json!(error.to_string()),
            )
        }
    };
    // Unlike the legacy implementation, onboarding never truncates local tables.
    let save_configuration = sqlx::query(
        "INSERT INTO configuration (id, configured, token, mode, enable_sync, default_printer, last_sync) \
         VALUES (COALESCE(NULLIF(?, ''), lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))), 1, ?, 'business', 0, NULL, NULL)",
    )
    .bind(configuration_id)
    .bind(token)
    .execute(&mut *transaction)
    .await;
    if let Err(error) = save_configuration {
        let _ = transaction.rollback().await;
        return response(
            false,
            "Error al guardar la configuración",
            json!(error.to_string()),
        );
    }

    let Some(branch_map) = branch_payload.as_object() else {
        let _ = transaction.rollback().await;
        return response(false, "Error al guardar la sucursal", Value::Null);
    };
    let save_branch = sqlx::query(
        "INSERT INTO branches (id, id_company, branch_name, branch_alias, is_main, pin_enabled, pin, logo, timezone) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(branch_map.get("id").and_then(Value::as_str))
    .bind(branch_map.get("id_company").and_then(Value::as_str))
    .bind(branch_map.get("branch_name").and_then(Value::as_str))
    .bind(branch_map.get("branch_alias").and_then(Value::as_str))
    .bind(branch_map.get("is_main").and_then(Value::as_bool).unwrap_or(false))
    .bind(branch_map.get("pin_enabled").and_then(Value::as_bool).unwrap_or(false))
    .bind(branch_map.get("pin").and_then(Value::as_str))
    .bind(branch_map.get("logo").and_then(Value::as_str))
    .bind(branch_map.get("timezone").and_then(Value::as_str))
    .execute(&mut *transaction)
    .await;
    if let Err(error) = save_branch {
        let _ = transaction.rollback().await;
        return response(
            false,
            "Error al guardar la sucursal",
            json!(error.to_string()),
        );
    }
    if let Err(error) = transaction.commit().await {
        return response(
            false,
            "Error al guardar la configuración",
            json!(error.to_string()),
        );
    }
    response(
        true,
        "Configuración guardada",
        json!({ "configuration": configuration, "branch": branch_payload }),
    )
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_default_printer(
    printer_name: Option<String>,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(set_default_printer_record(pool.inner(), printer_name).await)
}

async fn set_default_printer_record(pool: &SqlitePool, printer_name: Option<String>) -> Value {
    match sqlx::query("UPDATE configuration SET default_printer = ?")
        .bind(printer_name)
        .execute(pool)
        .await
    {
        Ok(_) => response(true, "Impresora por defecto actualizada", Value::Null),
        Err(error) => response(
            false,
            "Error al actualizar la impresora por defecto",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_configuration(
    configuration: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_configuration_record(pool.inner(), configuration).await)
}

async fn update_configuration_record(pool: &SqlitePool, configuration: Value) -> Value {
    let Some(configuration) = configuration.as_object() else {
        return response(
            false,
            "Error al actualizar la configuración",
            json!("Payload inválido"),
        );
    };
    let Some(id) = configuration.get("id").and_then(Value::as_str) else {
        return response(
            false,
            "Error al actualizar la configuración",
            json!("Falta el id"),
        );
    };
    let configured = configuration
        .get("configured")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let enable_sync = configuration
        .get("enable_sync")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mode = configuration
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("offline");
    let default_printer = configuration.get("default_printer").and_then(Value::as_str);
    match sqlx::query("UPDATE configuration SET configured = ?, mode = ?, default_printer = ?, enable_sync = ?, last_sync = ? WHERE id = ?")
        .bind(configured)
        .bind(mode)
        .bind(default_printer)
        .bind(enable_sync)
        .bind(configuration.get("last_sync").and_then(Value::as_str))
        .bind(id)
        .execute(pool)
        .await
    {
        Ok(result) => response(true, "Configuración actualizada", json!(result.rows_affected())),
        Err(error) => response(false, "Error al actualizar la configuración", json!(error.to_string())),
    }
}

#[tauri::command]
pub async fn create_configuration(
    configuration: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_configuration_record(pool.inner(), configuration).await)
}

async fn create_configuration_record(pool: &SqlitePool, configuration: Value) -> Value {
    let Some(configuration) = configuration.as_object() else {
        return response(
            false,
            "Error al guardar la configuración",
            json!("Payload inválido"),
        );
    };
    let id = configuration.get("id").and_then(Value::as_str);
    let token = configuration.get("token").and_then(Value::as_str);
    let mode = configuration
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("offline");
    let default_printer = configuration.get("default_printer").and_then(Value::as_str);
    let configured = configuration
        .get("configured")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let enable_sync = configuration
        .get("enable_sync")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    match sqlx::query("INSERT INTO configuration (id, configured, token, mode, default_printer, enable_sync, last_sync) VALUES (COALESCE(NULLIF(?, ''), lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))), ?, ?, ?, ?, ?, ?)")
        .bind(id)
        .bind(configured)
        .bind(token)
        .bind(mode)
        .bind(default_printer)
        .bind(enable_sync)
        .bind(configuration.get("last_sync").and_then(Value::as_str))
        .execute(pool)
        .await
    {
        Ok(result) => response(true, "Configuración guardada", json!(result.last_insert_rowid())),
        Err(error) => response(false, "Error al guardar la configuración", json!(error.to_string())),
    }
}

pub(crate) async fn token(pool: &SqlitePool) -> Result<String, String> {
    let token: Option<String> = sqlx::query_scalar("SELECT token FROM configuration LIMIT 1")
        .fetch_optional(pool)
        .await
        .map_err(|error| error.to_string())?
        .flatten();
    token
        .filter(|token| !token.is_empty())
        .ok_or_else(|| "Token no encontrado".into())
}

pub(crate) fn camel_to_snake(value: Value) -> Value {
    match value {
        Value::Object(object) => {
            let mut converted = Map::new();
            for (key, value) in object {
                let mut snake = String::new();
                for character in key.chars() {
                    if character.is_ascii_uppercase() {
                        snake.push('_');
                        snake.push(character.to_ascii_lowercase());
                    } else {
                        snake.push(character);
                    }
                }
                converted.insert(snake, camel_to_snake(value));
            }
            Value::Object(converted)
        }
        Value::Array(values) => Value::Array(values.into_iter().map(camel_to_snake).collect()),
        value => value,
    }
}
