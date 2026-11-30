use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, SqlitePool};
use tauri::State;

use crate::json_sql::{object, push_bind, response, set_column_names};

const CATEGORY_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "id_branch",
    "name",
    "description",
    "status",
    "created_at",
    "updated_at",
    "synced_at",
];

#[derive(FromRow)]
struct CategoryRow {
    id: String,
    id_company: String,
    id_branch: String,
    name: String,
    description: Option<String>,
    status: String,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
}

impl From<CategoryRow> for Value {
    fn from(category: CategoryRow) -> Self {
        json!({
            "id": category.id,
            "id_company": category.id_company,
            "id_branch": category.id_branch,
            "name": category.name,
            "description": category.description,
            "status": category.status,
            "created_at": category.created_at,
            "updated_at": category.updated_at,
            "synced_at": category.synced_at,
        })
    }
}

#[tauri::command]
pub async fn get_categories(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_categories_record(pool.inner()).await)
}

async fn get_categories_record(pool: &SqlitePool) -> Value {
    match sqlx::query_as::<_, CategoryRow>("SELECT * FROM categories")
        .fetch_all(pool)
        .await
    {
        Ok(categories) if categories.is_empty() => {
            response(false, "Categorias no encontradas", json!([]))
        }
        Ok(categories) => response(
            true,
            "Categorias encontradas",
            Value::Array(categories.into_iter().map(Value::from).collect()),
        ),
        Err(error) => response(
            false,
            "Error al traer las categorias",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn create_category(
    category: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_category_record(pool.inner(), category).await)
}

async fn create_category_record(pool: &SqlitePool, category: Value) -> Value {
    let category = match object(category) {
        Ok(category) => category,
        Err(error) => return error,
    };
    let fields = category_fields(&category);
    if fields.is_empty() {
        return response(false, "Error al crear la categoria", json!("Payload vacío"));
    }

    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO categories (");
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
        Ok(result) => response(
            true,
            "Categoria creada",
            json!([result.last_insert_rowid()]),
        ),
        Err(error) => response(
            false,
            "Error al crear la categoria",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_category(
    category: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(update_category_record(pool.inner(), category).await)
}

async fn update_category_record(pool: &SqlitePool, category: Value) -> Value {
    let category = match object(category) {
        Ok(category) => category,
        Err(error) => return error,
    };
    let Some(id) = category.get("id") else {
        return response(
            false,
            "Error al actualizar la categoria",
            json!("Falta el id"),
        );
    };
    let fields: Vec<_> = category_fields(&category)
        .into_iter()
        .filter(|(field, _)| {
            *field != "created_at" && *field != "updated_at" && *field != "synced_at"
        })
        .collect();

    let mut query = QueryBuilder::<Sqlite>::new("UPDATE categories SET ");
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
        Ok(result) => response(true, "Categoria actualizada", json!(result.rows_affected())),
        Err(error) => response(
            false,
            "Error al actualizar la categoria",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn delete_category(id: String, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(delete_category_record(pool.inner(), id).await)
}

async fn delete_category_record(pool: &SqlitePool, id: String) -> Value {
    match sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
    {
        Ok(result) => response(true, "Categoria eliminada", json!(result.rows_affected())),
        Err(error) => response(
            false,
            "Error al eliminar la categoria",
            json!(error.to_string()),
        ),
    }
}

fn category_fields(category: &Map<String, Value>) -> Vec<(&'static str, Value)> {
    CATEGORY_FIELDS
        .iter()
        .filter_map(|field| category.get(*field).map(|value| (*field, value.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::json;

    use super::{
        create_category_record, delete_category_record, get_categories_record,
        update_category_record,
    };

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-categories-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn categories_support_list_create_update_and_delete() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let create = create_category_record(
                &pool,
                json!({
                    "id_company": "00000000-0000-4000-8000-000000000011",
                    "id_branch": "00000000-0000-4000-8000-000000000012",
                    "name": "TAURI-CATEGORY-TEST",
                    "description": "Fixture de categorías",
                    "status": "active"
                }),
            )
            .await;
            assert_eq!(create["success"], true);

            let id: String = sqlx::query_scalar("SELECT id FROM categories WHERE name = ?")
                .bind("TAURI-CATEGORY-TEST")
                .fetch_one(&pool)
                .await?;
            let listed = get_categories_record(&pool).await;
            assert!(listed["response"]
                .as_array()
                .unwrap()
                .iter()
                .any(|category| category["id"] == id));

            let updated = update_category_record(
                &pool,
                json!({
                    "id": id,
                    "id_company": "00000000-0000-4000-8000-000000000011",
                    "id_branch": "00000000-0000-4000-8000-000000000012",
                    "name": "TAURI-CATEGORY-UPDATED",
                    "description": "Actualizada",
                    "status": "inactive"
                }),
            )
            .await;
            assert_eq!(updated["success"], true);
            assert_eq!(updated["response"], 1);

            let deleted = delete_category_record(&pool, id).await;
            assert_eq!(deleted["success"], true);
            assert_eq!(deleted["response"], 1);
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("category CRUD should work with the legacy response contract");
    }
}
