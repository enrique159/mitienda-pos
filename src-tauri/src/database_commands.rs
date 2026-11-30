use std::collections::HashSet;

use serde_json::{json, Value};
use sqlx::SqlitePool;
use tauri::State;

use crate::json_sql::response;

#[tauri::command]
pub async fn clear_database(payload: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(clear_database_record(pool.inner(), payload).await)
}

async fn clear_database_record(pool: &SqlitePool, payload: Value) -> Value {
    let excluded_tables: HashSet<String> = payload
        .get("excludedTables")
        .or_else(|| payload.get("excluded_tables"))
        .and_then(Value::as_array)
        .map(|tables| {
            tables
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_else(|| HashSet::from(["taxes".to_owned()]));

    let tables = match sqlx::query_scalar::<_, String>(
        "SELECT name FROM sqlite_master \
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name != '_sqlx_migrations'",
    )
    .fetch_all(pool)
    .await
    {
        Ok(tables) => tables,
        Err(error) => {
            return response(
                false,
                "Error al limpiar las tablas",
                json!(error.to_string()),
            )
        }
    };

    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al limpiar las tablas",
                json!(error.to_string()),
            )
        }
    };

    for table in tables {
        if excluded_tables.contains(&table) {
            continue;
        }
        // The identifier comes from sqlite_master, but quote it so legacy/custom
        // table names cannot alter the statement.
        let quoted_table = format!("\"{}\"", table.replace('"', "\"\""));
        if let Err(error) = sqlx::query(&format!("DELETE FROM {quoted_table}"))
            .execute(&mut *transaction)
            .await
        {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al limpiar las tablas",
                json!(error.to_string()),
            );
        }
    }

    let has_sequence_table: Result<i64, sqlx::Error> = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'sqlite_sequence'",
    )
    .fetch_one(&mut *transaction)
    .await;
    match has_sequence_table {
        Ok(count) if count > 0 => {
            if let Err(error) = sqlx::query("DELETE FROM sqlite_sequence")
                .execute(&mut *transaction)
                .await
            {
                let _ = transaction.rollback().await;
                return response(
                    false,
                    "Error al limpiar las tablas",
                    json!(error.to_string()),
                );
            }
        }
        Ok(_) => {}
        Err(error) => {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al limpiar las tablas",
                json!(error.to_string()),
            );
        }
    }

    match transaction.commit().await {
        Ok(()) => response(
            true,
            "Todas las tablas han sido limpiadas correctamente",
            Value::Null,
        ),
        Err(error) => response(
            false,
            "Error al limpiar las tablas",
            json!(error.to_string()),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::SystemTime};

    use serde_json::json;
    use sqlx::SqlitePool;

    use crate::database;

    use super::clear_database_record;

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system time should be after the Unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-clear-database-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn clears_only_requested_tables_and_preserves_tauri_migration_state() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool: SqlitePool = database::connect(path.clone()).await?;
            sqlx::query("CREATE TABLE clear_target (id INTEGER PRIMARY KEY, value TEXT)")
                .execute(&pool)
                .await?;
            sqlx::query("CREATE TABLE clear_keep (id INTEGER PRIMARY KEY, value TEXT)")
                .execute(&pool)
                .await?;
            sqlx::query("INSERT INTO clear_target (value) VALUES ('delete me')")
                .execute(&pool)
                .await?;
            sqlx::query("INSERT INTO clear_keep (value) VALUES ('preserve me')")
                .execute(&pool)
                .await?;

            let cleared =
                clear_database_record(&pool, json!({ "excludedTables": ["taxes", "clear_keep"] }))
                    .await;
            assert_eq!(cleared["success"], true);

            let target_rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM clear_target")
                .fetch_one(&pool)
                .await?;
            let kept_rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM clear_keep")
                .fetch_one(&pool)
                .await?;
            let migrations: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations")
                .fetch_one(&pool)
                .await?;
            assert_eq!(target_rows, 0);
            assert_eq!(kept_rows, 1);
            assert!(migrations > 0);

            pool.close().await;
            Ok::<_, sqlx::Error>(())
        });
        result.expect("database cleanup should preserve excluded and migration tables");
        let _ = std::fs::remove_file(path);
    }
}
