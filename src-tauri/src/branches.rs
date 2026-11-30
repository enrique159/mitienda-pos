use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use sqlx::{FromRow, SqlitePool};
use std::path::Path;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use crate::{json_sql::response, remote};

#[derive(FromRow)]
struct BranchRow {
    id: String,
    id_company: String,
    branch_name: String,
    branch_alias: String,
    is_main: i64,
    pin_enabled: i64,
    pin: Option<String>,
    logo: Option<String>,
    ticket_config: Option<String>,
    timezone: String,
    pin_cancel_sale_required: i64,
    pin_cancel_sale: Option<String>,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
}

impl BranchRow {
    fn into_json(self) -> Value {
        let ticket_config = self
            .ticket_config
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(|value| serde_json::from_str(value).unwrap_or_else(|_| json!(value)))
            .unwrap_or_else(|| json!({}));
        json!({
            "id": self.id,
            "id_company": self.id_company,
            "branch_name": self.branch_name,
            "branch_alias": self.branch_alias,
            "is_main": self.is_main != 0,
            "pin_enabled": self.pin_enabled != 0,
            "pin": self.pin,
            "logo": self.logo,
            "ticket_config": ticket_config,
            "timezone": self.timezone,
            "pin_cancel_sale_required": self.pin_cancel_sale_required != 0,
            "pin_cancel_sale": self.pin_cancel_sale,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
        })
    }
}

#[tauri::command]
pub async fn get_branch_info(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_branch_info_record(pool.inner()).await)
}

async fn get_branch_info_record(pool: &SqlitePool) -> Value {
    match sqlx::query_as::<_, BranchRow>("SELECT * FROM branches LIMIT 1")
        .fetch_optional(pool)
        .await
    {
        Ok(Some(branch)) => response(true, "Sucursal encontrada", branch.into_json()),
        Ok(None) => response(false, "Sucursal no encontrada", Value::Null),
        Err(error) => response(
            false,
            "Error al traer la sucursal",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn get_branch_logo_data(
    app: AppHandle,
    pool: State<'_, SqlitePool>,
) -> Result<Option<String>, String> {
    let logo: Option<String> = sqlx::query_scalar("SELECT logo FROM branches LIMIT 1")
        .fetch_optional(pool.inner())
        .await
        .map_err(|error| error.to_string())?
        .flatten();
    let Some(logo) = logo.filter(|logo| !logo.trim().is_empty()) else {
        return Ok(None);
    };

    let path = Path::new(&logo);
    if path.components().count() != 1
        || path.file_name().and_then(|name| name.to_str()) != Some(logo.as_str())
    {
        return Err("La ruta del logo de sucursal no es válida".into());
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|extension| matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp"));
    let Some(extension) = extension else {
        return Ok(None);
    };
    let image_path = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?
        .join("resources")
        .join("images")
        .join(logo);
    let Ok(bytes) = std::fs::read(image_path) else {
        return Ok(None);
    };
    let mime = match extension.as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    Ok(Some(format!(
        "data:{mime};base64,{}",
        STANDARD.encode(bytes)
    )))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_branches_by_email(email: String) -> Result<Value, String> {
    Ok(get_branches_by_email_record(email).await)
}

async fn get_branches_by_email_record(email: String) -> Value {
    let result = remote::post("pos/companies/branches", &json!({ "email": email }), None).await;
    match result {
        Ok(data) => response(
            true,
            "Sucursales encontradas",
            data.get("data").cloned().unwrap_or(data),
        ),
        Err(error) => response(false, "Error al traer las sucursales", json!([error])),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn set_branch_logo(
    set_default_logo: bool,
    app: AppHandle,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(set_branch_logo_record(pool.inner(), set_default_logo, app).await)
}

async fn set_branch_logo_record(
    pool: &SqlitePool,
    set_default_logo: bool,
    app: AppHandle,
) -> Value {
    let logo = if set_default_logo {
        None
    } else {
        let (sender, receiver) = tokio::sync::oneshot::channel();
        app.dialog()
            .file()
            .add_filter("Imágenes", &["png", "jpg", "jpeg", "webp"])
            .pick_file(move |selection| {
                let _ = sender.send(selection);
            });
        let selected = match receiver.await {
            Ok(Some(file)) => match file.into_path() {
                Ok(path) => path,
                Err(error) => {
                    return response(
                        false,
                        "No se pudo abrir la imagen seleccionada",
                        json!(error.to_string()),
                    )
                }
            },
            Ok(None) => return response(false, "No se seleccionó ningún archivo", Value::Null),
            Err(error) => {
                return response(
                    false,
                    "No se pudo abrir el selector de archivos",
                    json!(error.to_string()),
                )
            }
        };
        let extension = selected
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|extension| matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp"));
        let Some(extension) = extension else {
            return response(false, "Formato de imagen no compatible", Value::Null);
        };
        let images_dir = match app.path().app_data_dir() {
            Ok(path) => path.join("resources").join("images"),
            Err(error) => {
                return response(
                    false,
                    "No se pudo guardar la imagen",
                    json!(error.to_string()),
                )
            }
        };
        if let Err(error) = std::fs::create_dir_all(&images_dir) {
            return response(
                false,
                "No se pudo guardar la imagen",
                json!(error.to_string()),
            );
        }
        let filename = format!("logo.{extension}");
        if let Err(error) = std::fs::copy(&selected, images_dir.join(&filename)) {
            return response(
                false,
                "No se pudo guardar la imagen",
                json!(error.to_string()),
            );
        }
        Some(filename)
    };

    match sqlx::query("UPDATE branches SET logo = ?, updated_at = CURRENT_TIMESTAMP, synced_at = NULL WHERE id = (SELECT id FROM branches LIMIT 1)")
        .bind(&logo)
        .execute(pool)
        .await
    {
        Ok(result) if result.rows_affected() > 0 => match sqlx::query_as::<_, BranchRow>("SELECT * FROM branches LIMIT 1")
            .fetch_optional(pool)
            .await
        {
            Ok(Some(branch)) => response(true, "Logo de sucursal actualizado", json!([branch.into_json()])),
            Ok(None) => response(false, "Sucursal no encontrada", Value::Null),
            Err(error) => response(false, "Error al actualizar el logo de la sucursal", json!(error.to_string())),
        },
        Ok(_) => response(false, "Sucursal no encontrada", Value::Null),
        Err(error) => response(false, "Error al actualizar el logo de la sucursal", json!(error.to_string())),
    }
}
