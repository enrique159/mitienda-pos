use std::{fs, path::PathBuf, time::Duration};

use sqlx::{
    migrate::Migrator,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    SqlitePool,
};

#[cfg(debug_assertions)]
mod dev_seed;

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

const REQUIRED_TAXES: &[RequiredTax] = &[
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "002",
        "002-1",
        "IVA",
        "tasa",
        Some(16.0),
        true,
        false,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "002",
        "002-2",
        "IVA",
        "tasa",
        Some(16.0),
        false,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120003",
        "002",
        "002-3",
        "IVA",
        "tasa",
        Some(10.666667),
        false,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "002",
        "002-4",
        "IVA",
        "tasa",
        Some(8.0),
        true,
        false,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "002",
        "002-5",
        "IVA",
        "tasa",
        Some(0.0),
        true,
        false,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "002",
        "002-6",
        "IVA",
        "exento",
        None,
        true,
        false,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-1",
        "IEPS",
        "tasa",
        Some(26.5),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-2",
        "IEPS",
        "tasa",
        Some(30.0),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-3",
        "IEPS",
        "tasa",
        Some(53.0),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-4",
        "IEPS",
        "tasa",
        Some(50.0),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-5",
        "IEPS",
        "tasa",
        Some(160.0),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-6",
        "IEPS",
        "tasa",
        Some(30.4),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-7",
        "IEPS",
        "tasa",
        Some(25.0),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-8",
        "IEPS",
        "tasa",
        Some(9.0),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-9",
        "IEPS",
        "tasa",
        Some(8.0),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-10",
        "IEPS",
        "tasa",
        Some(7.0),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-11",
        "IEPS",
        "tasa",
        Some(6.0),
        true,
        true,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-12",
        "IEPS",
        "tasa",
        Some(3.0),
        true,
        false,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-13",
        "IEPS",
        "tasa",
        Some(0.0),
        true,
        false,
    ),
    RequiredTax::new(
        "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002",
        "003",
        "003-14",
        "IEPS",
        "cuota",
        Some(69.5255),
        false,
        true,
    ),
];

struct RequiredTax {
    company_id: &'static str,
    code: &'static str,
    identifier: &'static str,
    name: &'static str,
    tax_type: &'static str,
    value: Option<f64>,
    transferred: bool,
    withheld: bool,
}

impl RequiredTax {
    const fn new(
        company_id: &'static str,
        code: &'static str,
        identifier: &'static str,
        name: &'static str,
        tax_type: &'static str,
        value: Option<f64>,
        transferred: bool,
        withheld: bool,
    ) -> Self {
        Self {
            company_id,
            code,
            identifier,
            name,
            tax_type,
            value,
            transferred,
            withheld,
        }
    }
}

/// Opens the legacy database path, applies additive/idempotent schema migrations,
/// and runs Knex's required tax seed only when the SQLite file is first created.
pub async fn connect(path: PathBuf) -> Result<SqlitePool, sqlx::Error> {
    #[cfg(debug_assertions)]
    let seed_development_data = development_seed_enabled();
    #[cfg(not(debug_assertions))]
    let seed_development_data = false;

    connect_with_seed_option(path, seed_development_data).await
}

async fn connect_with_seed_option(
    path: PathBuf,
    seed_development_data: bool,
) -> Result<SqlitePool, sqlx::Error> {
    #[cfg(not(debug_assertions))]
    let _ = seed_development_data;

    let is_new_database = !path.exists();

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(sqlx::Error::Io)?;
    }

    let options = SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        // Knex's standard sqlite3 connections leave enforcement disabled. Keep
        // that legacy runtime behavior, including the historical `companies` FK.
        .foreign_keys(false)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    MIGRATOR.run(&pool).await?;

    if is_new_database {
        #[cfg(debug_assertions)]
        if seed_development_data {
            eprintln!("Applying Tauri development seed (MITIENDA_SEED=true).");
            dev_seed::seed(&pool).await?;
        }

        seed_required_taxes(&pool).await?;
    }

    Ok(pool)
}

#[cfg(debug_assertions)]
fn development_seed_enabled() -> bool {
    std::env::var("MITIENDA_SEED")
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

async fn seed_required_taxes(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;

    for tax in REQUIRED_TAXES {
        sqlx::query(
            "INSERT INTO taxes \
             (id_company, code, identifier, name, type, value, transferred, withheld) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(tax.company_id)
        .bind(tax.code)
        .bind(tax.identifier)
        .bind(tax.name)
        .bind(tax.tax_type)
        .bind(tax.value)
        .bind(tax.transferred)
        .bind(tax.withheld)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use sqlx::Row;

    use super::{connect_with_seed_option, REQUIRED_TAXES};

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system time should be after the Unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn initializes_legacy_schema_and_seeds_taxes_only_for_new_file() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = connect_with_seed_option(path.clone(), false).await?;

            let user_tables: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM sqlite_master \
                 WHERE type = 'table' AND name NOT LIKE '_sqlx_%'",
            )
            .fetch_one(&pool)
            .await?;
            assert_eq!(user_tables, 24);

            let seeded_taxes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM taxes")
                .fetch_one(&pool)
                .await?;
            assert_eq!(seeded_taxes, REQUIRED_TAXES.len() as i64);

            let inventory_fk = sqlx::query("PRAGMA foreign_key_list(iventories)")
                .fetch_all(&pool)
                .await?;
            assert!(inventory_fk.iter().any(|row| matches!(
                row.try_get::<String, _>("table"),
                Ok(table) if table == "companies"
            )));

            sqlx::query("UPDATE taxes SET value = 99 WHERE identifier = '002-1'")
                .execute(&pool)
                .await?;
            pool.close().await;

            let reopened_pool = connect_with_seed_option(path.clone(), true).await?;
            let existing_tax_value: i64 =
                sqlx::query_scalar("SELECT value FROM taxes WHERE identifier = '002-1'")
                    .fetch_one(&reopened_pool)
                    .await?;
            assert_eq!(existing_tax_value, 99);
            reopened_pool.close().await;

            Ok::<(), sqlx::Error>(())
        });

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("temporary database should initialize and reopen cleanly");
    }

    #[test]
    fn applies_development_records_when_enabled_for_a_new_file() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = connect_with_seed_option(path.clone(), true).await?;

            let configuration: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM configuration WHERE configured = 1")
                    .fetch_one(&pool)
                    .await?;
            let categories: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
                .fetch_one(&pool)
                .await?;
            let providers: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM providers")
                .fetch_one(&pool)
                .await?;
            let products: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
                .fetch_one(&pool)
                .await?;
            let customer: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM customers WHERE email = 'jose@mail.com' AND has_credit = 1",
            )
            .fetch_one(&pool)
            .await?;
            let seeded_taxes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM taxes")
                .fetch_one(&pool)
                .await?;

            assert_eq!(configuration, 1);
            assert_eq!(categories, 7);
            assert_eq!(providers, 2);
            assert_eq!(products, 11);
            assert_eq!(customer, 1);
            assert_eq!(seeded_taxes, REQUIRED_TAXES.len() as i64);

            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("development seed should initialize sample data in a temporary database");
    }
}
