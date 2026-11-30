use serde_json::Value;
use sqlx::{sqlite::Sqlite, QueryBuilder};

pub(crate) fn response(success: bool, message: &str, response: Value) -> Value {
    serde_json::json!({
        "success": success,
        "message": message,
        "response": response,
    })
}

pub(crate) fn push_bind(builder: &mut QueryBuilder<'_, Sqlite>, value: &Value) {
    match value {
        Value::Null => {
            builder.push_bind(Option::<String>::None);
        }
        Value::Bool(value) => {
            builder.push_bind(if *value { 1_i64 } else { 0_i64 });
        }
        Value::Number(value) => {
            if let Some(value) = value.as_i64() {
                builder.push_bind(value);
            } else if let Some(value) = value.as_f64() {
                builder.push_bind(value);
            } else {
                builder.push_bind(value.to_string());
            }
        }
        Value::String(value) => {
            builder.push_bind(value.clone());
        }
        Value::Array(_) | Value::Object(_) => {
            builder.push_bind(serde_json::to_string(value).unwrap_or_default());
        }
    }
}

pub(crate) fn object(value: Value) -> Result<serde_json::Map<String, Value>, Value> {
    value.as_object().cloned().ok_or_else(|| {
        response(
            false,
            "Payload inválido",
            serde_json::json!("Se esperaba un objeto JSON"),
        )
    })
}

pub(crate) fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|value| value != 0.0),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

pub(crate) fn set_column_names(builder: &mut QueryBuilder<'_, Sqlite>, fields: &[(&str, Value)]) {
    for (index, (field, _)) in fields.iter().enumerate() {
        if index > 0 {
            builder.push(", ");
        }
        builder.push(*field);
    }
}
