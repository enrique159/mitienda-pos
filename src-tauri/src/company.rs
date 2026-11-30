use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, QueryBuilder, Row, SqlitePool};
use tauri::State;

use crate::{
    configuration,
    json_sql::{push_bind, response, set_column_names},
    remote,
};

const COMPANY_FIELDS: &[&str] = &[
    "id",
    "id_user",
    "trade_name",
    "legal_name",
    "tax_id",
    "email",
    "phone",
    "fiscal_address",
    "postal_code",
    "neighborhood",
    "municipality",
    "state",
    "country",
    "business_type",
    "business_description",
    "default_currency",
    "default_tax",
    "voucher_type",
    "default_payment_method",
    "default_payment_form",
    "ai_enabled",
    "created_at",
    "updated_at",
    "synced_at",
];

#[tauri::command]
pub async fn get_company(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_company_record(pool.inner()).await)
}

async fn get_company_record(pool: &SqlitePool) -> Value {
    match sqlx::query("SELECT * FROM company LIMIT 1")
        .fetch_optional(pool)
        .await
    {
        Ok(Some(row)) => response(true, "Empresa encontrada", company_row_to_json(&row)),
        Ok(None) => response(true, "Empresa encontrada", json!({ "ai_enabled": false })),
        Err(error) => response(
            false,
            "Error al obtener la información de la empresa",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn get_pos_company(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_pos_company_record(pool.inner()).await)
}

async fn get_pos_company_record(pool: &SqlitePool) -> Value {
    let token = match configuration::token(pool).await {
        Ok(token) => token,
        Err(error) => return response(false, "Error al traer la configuración", json!(error)),
    };
    let data = match remote::get("pos/pos/company", Some(&token)).await {
        Ok(data) => data.get("data").cloned().unwrap_or(data),
        Err(error) => return response(false, "Error al traer la configuración", json!(error)),
    };
    let company = configuration::camel_to_snake(data);
    let Some(company) = company.as_object() else {
        return response(
            false,
            "Error al obtener la empresa",
            json!("Respuesta inválida del servidor"),
        );
    };
    save_company(pool, company).await
}

async fn save_company(pool: &SqlitePool, company: &Map<String, Value>) -> Value {
    let fields: Vec<_> = COMPANY_FIELDS
        .iter()
        .filter_map(|field| company.get(*field).map(|value| (*field, value.clone())))
        .collect();
    if fields.is_empty() {
        return response(
            false,
            "Error al guardar la empresa",
            json!("La respuesta no contiene campos conocidos"),
        );
    }
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO company (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    for (index, (_, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        push_bind(&mut query, value);
    }
    query.push(") RETURNING *");
    match query.build().fetch_one(pool).await {
        Ok(row) => response(true, "Empresa guardada", company_row_to_json(&row)),
        Err(error) => response(
            false,
            "Error al guardar la empresa",
            json!(error.to_string()),
        ),
    }
}

fn company_row_to_json(row: &sqlx::sqlite::SqliteRow) -> Value {
    let mut value = Map::new();
    for column in COMPANY_FIELDS {
        let field = if *column == "ai_enabled" {
            row.try_get::<Option<i64>, _>(*column)
                .map(|value| json!(value.unwrap_or(0) != 0))
        } else if matches!(*column, "postal_code" | "default_tax") {
            row.try_get::<Option<i64>, _>(*column)
                .map(|value| value.map_or(Value::Null, |value| json!(value)))
        } else {
            row.try_get::<Option<String>, _>(*column)
                .map(|value| value.map_or(Value::Null, |value| json!(value)))
        };
        if let Ok(field) = field {
            value.insert((*column).into(), field);
        }
    }
    Value::Object(value)
}
