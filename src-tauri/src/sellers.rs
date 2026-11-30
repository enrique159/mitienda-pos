use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, Row, SqlitePool};
use tauri::State;

use crate::{
    configuration,
    json_sql::{object, push_bind, response, set_column_names},
    remote,
};

const SELLER_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "name",
    "pin",
    "permissions",
    "status",
    "created_at",
    "updated_at",
    "synced_at",
];

#[derive(FromRow)]
struct SellerRow {
    id: String,
    id_company: String,
    name: Option<String>,
    pin: Option<String>,
    permissions: Option<i64>,
    status: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
    synced_at: Option<String>,
}

impl SellerRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id,
            "id_company": self.id_company,
            "name": self.name,
            "pin": self.pin,
            "permissions": self.permissions.unwrap_or(0),
            "status": self.status.unwrap_or_else(|| "active".into()),
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
        })
    }

    fn into_simple_json(self) -> Value {
        json!({ "id": self.id, "name": self.name, "pin": self.pin })
    }
}

#[tauri::command]
pub async fn get_sellers(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_sellers_record(pool.inner()).await)
}

async fn get_sellers_record(pool: &SqlitePool) -> Value {
    match sqlx::query_as::<_, SellerRow>("SELECT * FROM sellers WHERE status = 'active'")
        .fetch_all(pool)
        .await
    {
        Ok(sellers) if sellers.is_empty() => {
            response(false, "Vendedores no encontrados", json!([]))
        }
        Ok(sellers) => response(
            true,
            "Vendedores encontrados",
            Value::Array(
                sellers
                    .into_iter()
                    .map(SellerRow::into_simple_json)
                    .collect(),
            ),
        ),
        Err(error) => response(
            false,
            "Error al traer los vendedores",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn get_all_sellers(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_all_sellers_record(pool.inner()).await)
}

async fn get_all_sellers_record(pool: &SqlitePool) -> Value {
    match sqlx::query_as::<_, SellerRow>("SELECT * FROM sellers WHERE status != 'deleted'")
        .fetch_all(pool)
        .await
    {
        Ok(sellers) if sellers.is_empty() => {
            response(false, "Vendedores no encontrados", json!([]))
        }
        Ok(sellers) => response(
            true,
            "Vendedores encontrados",
            Value::Array(sellers.into_iter().map(SellerRow::into_json).collect()),
        ),
        Err(error) => response(
            false,
            "Error al traer los vendedores",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn get_pos_sellers(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_pos_sellers_record(pool.inner()).await)
}

async fn get_pos_sellers_record(pool: &SqlitePool) -> Value {
    let token = match configuration::token(pool).await {
        Ok(token) => token,
        Err(error) => return response(false, "Error al traer los vendedores", json!(error)),
    };
    let fetched = match remote::get("pos/sellers", Some(&token)).await {
        Ok(fetched) => fetched.get("data").cloned().unwrap_or(fetched),
        Err(error) => return response(false, "Error al traer los vendedores", json!(error)),
    };
    let Some(remote_sellers) = fetched.as_array() else {
        return response(
            false,
            "Error al traer los vendedores",
            json!("Respuesta inválida del servidor"),
        );
    };
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al guardar los vendedores",
                json!(error.to_string()),
            )
        }
    };
    let mut saved = Vec::with_capacity(remote_sellers.len());
    for remote_seller in remote_sellers {
        let snake_case = configuration::camel_to_snake(remote_seller.clone());
        let Some(seller) = snake_case.as_object() else {
            continue;
        };
        let fields = seller_fields(seller);
        let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO sellers (");
        set_column_names(&mut query, &fields);
        query.push(") VALUES (");
        for (index, (_, value)) in fields.iter().enumerate() {
            if index > 0 {
                query.push(", ");
            }
            push_bind(&mut query, value);
        }
        query.push(") RETURNING id, name, pin");
        match query.build().fetch_one(&mut *transaction).await {
            Ok(row) => saved.push(json!({
                "id": row.try_get::<String, _>("id").unwrap_or_default(),
                "name": row.try_get::<Option<String>, _>("name").ok().flatten(),
                "pin": row.try_get::<Option<String>, _>("pin").ok().flatten(),
            })),
            Err(error) => {
                let _ = transaction.rollback().await;
                return response(
                    false,
                    "Error al guardar los vendedores",
                    json!(error.to_string()),
                );
            }
        }
    }
    match transaction.commit().await {
        Ok(()) => response(true, "Vendedores guardados", Value::Array(saved)),
        Err(error) => response(
            false,
            "Error al guardar los vendedores",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn create_seller(seller: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(create_seller_record(pool.inner(), seller).await)
}

async fn create_seller_record(pool: &SqlitePool, seller: Value) -> Value {
    let seller = match object(seller) {
        Ok(seller) => seller,
        Err(error) => return error,
    };
    let fields = seller_fields(&seller);
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO sellers (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    for (index, (_, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        push_bind(&mut query, value);
    }
    query.push(") RETURNING *");

    match query.build_query_as::<SellerRow>().fetch_all(pool).await {
        Ok(sellers) => response(
            true,
            "Vendedor creado exitosamente",
            Value::Array(sellers.into_iter().map(SellerRow::into_json).collect()),
        ),
        Err(error) => response(
            false,
            "Error al crear el vendedor",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_seller(seller: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(update_seller_record(pool.inner(), seller).await)
}

async fn update_seller_record(pool: &SqlitePool, seller: Value) -> Value {
    let seller = match object(seller) {
        Ok(seller) => seller,
        Err(error) => return error,
    };
    let Some(id) = seller.get("id") else {
        return response(
            false,
            "Error al actualizar el vendedor",
            json!("Falta el id"),
        );
    };
    let fields: Vec<_> = seller_fields(&seller)
        .into_iter()
        .filter(|(field, _)| *field != "id")
        .collect();
    let mut query = QueryBuilder::<Sqlite>::new("UPDATE sellers SET ");
    for (index, (field, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        query.push(*field).push(" = ");
        push_bind(&mut query, value);
    }
    query.push(" WHERE id = ");
    push_bind(&mut query, id);
    query.push(" RETURNING *");

    match query.build_query_as::<SellerRow>().fetch_all(pool).await {
        Ok(sellers) => response(
            true,
            "Vendedor actualizado exitosamente",
            Value::Array(sellers.into_iter().map(SellerRow::into_json).collect()),
        ),
        Err(error) => response(
            false,
            "Error al actualizar el vendedor",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn update_permissions_seller(
    params: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_permissions_seller_record(pool.inner(), params).await)
}

async fn update_permissions_seller_record(pool: &SqlitePool, params: Value) -> Value {
    let Some(id) = params.get("id") else {
        return response(
            false,
            "Error al actualizar los permisos",
            json!("Falta el id"),
        );
    };
    let permissions = params.get("permissions").cloned().unwrap_or(json!(0));
    let mut query = QueryBuilder::<Sqlite>::new("UPDATE sellers SET permissions = ");
    push_bind(&mut query, &permissions);
    query.push(" WHERE id = ");
    push_bind(&mut query, id);
    query.push(" RETURNING *");
    match query.build_query_as::<SellerRow>().fetch_all(pool).await {
        Ok(sellers) => response(
            true,
            "Permisos actualizados exitosamente",
            Value::Array(sellers.into_iter().map(SellerRow::into_json).collect()),
        ),
        Err(error) => response(
            false,
            "Error al actualizar los permisos",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_seller_by_id(
    seller_id: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(delete_seller_record(pool.inner(), seller_id).await)
}

async fn delete_seller_record(pool: &SqlitePool, seller_id: String) -> Value {
    let active_sellers: Result<i64, sqlx::Error> =
        sqlx::query_scalar("SELECT COUNT(*) FROM sellers WHERE status = 'active'")
            .fetch_one(pool)
            .await;
    match active_sellers {
        Ok(count) if count < 2 => response(
            false,
            "No se puede eliminar el vendedor, debe haber al menos un vendedor activo",
            json!(seller_id),
        ),
        Err(error) => response(
            false,
            "Error al eliminar el vendedor",
            json!(error.to_string()),
        ),
        Ok(_) => match sqlx::query_as::<_, SellerRow>(
            "UPDATE sellers SET status = 'deleted' WHERE id = ? RETURNING *",
        )
        .bind(seller_id)
        .fetch_all(pool)
        .await
        {
            Ok(sellers) => response(
                true,
                "Vendedor eliminado exitosamente",
                Value::Array(sellers.into_iter().map(SellerRow::into_json).collect()),
            ),
            Err(error) => response(
                false,
                "Error al eliminar el vendedor",
                json!(error.to_string()),
            ),
        },
    }
}

#[tauri::command]
pub async fn start_session(params: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(start_session_record(pool.inner(), params).await)
}

async fn start_session_record(pool: &SqlitePool, params: Value) -> Value {
    let Some(id) = params.get("id").and_then(Value::as_str) else {
        return response(false, "Vendedor no encontrado", params);
    };
    let seller = sqlx::query_as::<_, SellerRow>("SELECT * FROM sellers WHERE id = ? LIMIT 1")
        .bind(id)
        .fetch_optional(pool)
        .await;
    match seller {
        Ok(None) => response(false, "Vendedor no encontrado", params),
        Err(error) => response(false, "Vendedor no encontrado", json!(error.to_string())),
        Ok(Some(seller)) => {
            let pin_matches = seller.pin.as_deref() == params.get("pin").and_then(Value::as_str);
            if !pin_matches {
                response(false, "PIN incorrecto", params)
            } else {
                response(true, "Vendedor encontrado", seller.into_json())
            }
        }
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn close_session(
    seller_id: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(close_session_record(pool.inner(), seller_id).await)
}

async fn close_session_record(pool: &SqlitePool, seller_id: String) -> Value {
    match sqlx::query_as::<_, SellerRow>("SELECT * FROM sellers WHERE id = ? LIMIT 1")
        .bind(seller_id)
        .fetch_optional(pool)
        .await
    {
        Ok(Some(seller)) => response(
            "true" == "true",
            "Vendedor cerrado exitosamente",
            seller.into_json(),
        ),
        Ok(None) => response(false, "Vendedor no encontrado", Value::Null),
        Err(error) => response(false, "Error al cerrar sesión", json!(error.to_string())),
    }
}

fn seller_fields(seller: &Map<String, Value>) -> Vec<(&'static str, Value)> {
    SELLER_FIELDS
        .iter()
        .filter_map(|field| seller.get(*field).map(|value| (*field, value.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::json;

    use super::{
        create_seller_record, delete_seller_record, get_all_sellers_record, get_sellers_record,
        start_session_record, update_permissions_seller_record, update_seller_record,
    };

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-sellers-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn sellers_keep_simple_views_pin_validation_permissions_and_soft_delete() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let company = "00000000-0000-4000-8000-000000000001";
            let first_id = "00000000-0000-4000-8000-000000000061";
            sqlx::query("INSERT INTO sellers (id, id_company, name, pin, permissions) VALUES (?, ?, ?, ?, ?)")
                .bind(first_id)
                .bind(company)
                .bind("TAURI-SELLER-TEST")
                .bind("4321")
                .bind(7_i64)
                .execute(&pool)
                .await?;
            let created = create_seller_record(
                &pool,
                json!({
                    "id_company": company,
                    "name": "TAURI-SELLER-SECOND",
                    "pin": "1234",
                    "permissions": 3
                }),
            )
            .await;
            assert_eq!(created["success"], true);
            let second_id: String = sqlx::query_scalar("SELECT id FROM sellers WHERE name = ?")
                .bind("TAURI-SELLER-SECOND")
                .fetch_one(&pool)
                .await?;

            assert_eq!(
                get_sellers_record(&pool).await["response"]
                    .as_array()
                    .unwrap()
                    .len(),
                2
            );
            assert_eq!(
                get_all_sellers_record(&pool).await["response"]
                    .as_array()
                    .unwrap()
                    .len(),
                2
            );
            assert_eq!(
                start_session_record(&pool, json!({ "id": first_id, "pin": "4321" })).await
                    ["success"],
                true
            );
            assert_eq!(
                start_session_record(&pool, json!({ "id": first_id, "pin": "bad" })).await
                    ["message"],
                "PIN incorrecto"
            );
            assert_eq!(
                update_permissions_seller_record(
                    &pool,
                    json!({ "id": first_id, "permissions": 11 })
                )
                .await["response"][0]["permissions"],
                11
            );
            let updated = update_seller_record(
                &pool,
                json!({ "id": second_id, "name": "TAURI-SELLER-UPDATED" }),
            )
            .await;
            assert_eq!(updated["success"], true);
            assert_eq!(
                delete_seller_record(&pool, first_id.into()).await["success"],
                true
            );
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("seller features should preserve the legacy response and access rules");
    }
}
