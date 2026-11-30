use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, SqlitePool};
use tauri::State;

const PRODUCT_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "id_category",
    "id_provider",
    "name",
    "sku",
    "barcode",
    "description",
    "unit_measurement",
    "is_bulk",
    "unlimited_stock",
    "stock",
    "stock_minimum",
    "purchase_price",
    "selling_price",
    "taxes",
    "is_active",
    "has_expiration_date",
    "expiration_date",
    "requires_quantity",
    "is_composite",
    "status",
];

#[derive(FromRow)]
struct ProductRow {
    id: String,
    id_company: String,
    id_category: String,
    id_provider: String,
    name: String,
    sku: String,
    barcode: Option<String>,
    description: Option<String>,
    unit_measurement: String,
    is_bulk: i64,
    unlimited_stock: i64,
    stock: Option<i64>,
    stock_minimum: Option<i64>,
    purchase_price: Option<i64>,
    selling_price: i64,
    taxes: Option<String>,
    is_active: i64,
    has_expiration_date: i64,
    expiration_date: Option<String>,
    requires_quantity: Option<i64>,
    is_composite: i64,
    status: String,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
    provider: Option<String>,
    category: Option<String>,
}

impl ProductRow {
    fn into_json(self, normalize: bool, include_relation_names: bool) -> Value {
        let taxes = if normalize {
            self.taxes
                .as_deref()
                .filter(|taxes| !taxes.is_empty())
                .map(|taxes| serde_json::from_str(taxes).unwrap_or_else(|_| json!(taxes)))
                .unwrap_or_else(|| json!([]))
        } else {
            json!(self.taxes)
        };
        let is_bulk = if normalize {
            json!(self.is_bulk == 1)
        } else {
            json!(self.is_bulk)
        };
        let unlimited_stock = if normalize {
            json!(self.unlimited_stock == 1)
        } else {
            json!(self.unlimited_stock)
        };
        let is_active = if normalize {
            json!(self.is_active == 1)
        } else {
            json!(self.is_active)
        };

        let mut product = json!({
            "id": self.id,
            "id_company": self.id_company,
            "id_category": self.id_category,
            "id_provider": self.id_provider,
            "name": self.name,
            "sku": self.sku,
            "barcode": self.barcode,
            "description": self.description,
            "unit_measurement": self.unit_measurement,
            "is_bulk": is_bulk,
            "unlimited_stock": unlimited_stock,
            "stock": self.stock,
            "stock_minimum": self.stock_minimum,
            "purchase_price": self.purchase_price,
            "selling_price": self.selling_price,
            "taxes": taxes,
            "is_active": is_active,
            "has_expiration_date": self.has_expiration_date,
            "expiration_date": self.expiration_date,
            "requires_quantity": self.requires_quantity,
            "is_composite": self.is_composite,
            "status": self.status,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
        });

        if include_relation_names {
            if let Some(product) = product.as_object_mut() {
                product.insert("provider".into(), json!(self.provider));
                product.insert("category".into(), json!(self.category));
            }
        }

        if normalize {
            if let Some(product) = product.as_object_mut() {
                // The legacy normalizer adds these flags even though they do not
                // exist in the products table; parseBoolean(undefined) is false.
                product.insert("is_available".into(), json!(false));
                product.insert("is_service".into(), json!(false));
                product.insert("is_taxable".into(), json!(false));
                product.insert("is_visible".into(), json!(false));
            }
        }

        product
    }
}

#[derive(FromRow)]
struct DiscountRow {
    id: String,
    id_company: String,
    id_branch: String,
    description: Option<String>,
    r#type: String,
    value: f64,
    condition_quantity: Option<i64>,
    discount_for_one: i64,
    start_date: String,
    end_date: Option<String>,
    schedule: Option<String>,
    status: String,
    created_at: String,
    updated_at: String,
    synced_at: Option<String>,
}

impl DiscountRow {
    fn into_json(self) -> Result<Value, serde_json::Error> {
        let schedule = self
            .schedule
            .as_deref()
            .filter(|schedule| !schedule.is_empty())
            .map(serde_json::from_str)
            .transpose()?
            .unwrap_or_else(|| json!([]));

        Ok(json!({
            "id": self.id,
            "id_company": self.id_company,
            "id_branch": self.id_branch,
            "description": self.description,
            "type": self.r#type,
            "value": self.value,
            "condition_quantity": self.condition_quantity,
            "discount_for_one": self.discount_for_one,
            "start_date": self.start_date,
            "end_date": self.end_date,
            "schedule": schedule,
            "status": self.status,
            "created_at": self.created_at,
            "updated_at": self.updated_at,
            "synced_at": self.synced_at,
        }))
    }
}

enum SqliteValue {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
}

impl SqliteValue {
    fn from_json(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(value) => Self::Integer(if *value { 1 } else { 0 }),
            Value::Number(value) => value
                .as_i64()
                .map(Self::Integer)
                .or_else(|| value.as_f64().map(Self::Real))
                .unwrap_or_else(|| Self::Text(value.to_string())),
            Value::String(value) => Self::Text(value.clone()),
            Value::Array(_) | Value::Object(_) => {
                Self::Text(serde_json::to_string(value).unwrap_or_default())
            }
        }
    }

    fn push_bind<'args>(&self, builder: &mut QueryBuilder<'args, Sqlite>) {
        match self {
            Self::Null => {
                builder.push_bind(Option::<String>::None);
            }
            Self::Integer(value) => {
                builder.push_bind(*value);
            }
            Self::Real(value) => {
                builder.push_bind(*value);
            }
            Self::Text(value) => {
                builder.push_bind(value.clone());
            }
        }
    }
}

fn taxes_for_write(product: &mut Map<String, Value>) -> Result<(), serde_json::Error> {
    let taxes = product
        .get("taxes")
        .filter(|taxes| is_truthy(taxes))
        .cloned()
        .unwrap_or_else(|| json!([]));
    product.insert(
        "taxes".into(),
        Value::String(serde_json::to_string(&taxes)?),
    );
    Ok(())
}

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|value| value != 0.0),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn response(success: bool, message: &str, data: Value) -> Value {
    json!({ "success": success, "message": message, "response": data })
}

fn products_error(error: impl std::fmt::Display) -> Value {
    response(
        false,
        "Error al traer los productos",
        json!(error.to_string()),
    )
}

#[tauri::command]
pub async fn get_products(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(list_products(pool.inner(), ProductFilter::All, false).await)
}

#[tauri::command]
pub async fn get_active_products(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(list_products(pool.inner(), ProductFilter::Active, true).await)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_products_by_category(
    category_id: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(list_products(pool.inner(), ProductFilter::Category(category_id), true).await)
}

enum ProductFilter {
    All,
    Active,
    Category(String),
}

async fn list_products(pool: &SqlitePool, filter: ProductFilter, with_discounts: bool) -> Value {
    let (sql, category_id) = match &filter {
        ProductFilter::All => (
            "SELECT products.*, providers.name AS provider, categories.name AS category \
             FROM products \
             LEFT JOIN providers ON products.id_provider = providers.id \
             LEFT JOIN categories ON products.id_category = categories.id \
             GROUP BY products.id",
            None,
        ),
        ProductFilter::Active => (
            "SELECT products.*, providers.name AS provider, categories.name AS category \
             FROM products \
             LEFT JOIN providers ON products.id_provider = providers.id \
             LEFT JOIN categories ON products.id_category = categories.id \
             WHERE products.is_active = 1 \
             GROUP BY products.id",
            None,
        ),
        ProductFilter::Category(category_id) => (
            "SELECT products.*, providers.name AS provider, categories.name AS category \
             FROM products \
             LEFT JOIN providers ON products.id_provider = providers.id \
             LEFT JOIN categories ON products.id_category = categories.id \
             WHERE products.id_category = ? AND products.is_active = 1 \
             GROUP BY products.id",
            Some(category_id.as_str()),
        ),
    };

    let query = sqlx::query_as::<_, ProductRow>(sql);
    let query = match category_id {
        Some(category_id) => query.bind(category_id),
        None => query,
    };

    let products = match query.fetch_all(pool).await {
        Ok(products) => products,
        Err(error) => return products_error(error),
    };

    if products.is_empty() {
        return response(false, "Productos no encontrados", json!([]));
    }

    let mut result = Vec::with_capacity(products.len());
    for product in products {
        let product_id = product.id.clone();
        let mut product = product.into_json(true, true);

        if with_discounts {
            match discounts_for_product(pool, &product_id).await {
                Ok(discounts) => {
                    if let Some(fields) = product.as_object_mut() {
                        fields.insert("discounts".into(), Value::Array(discounts));
                    }
                }
                Err(error) => return products_error(error),
            }
        }

        result.push(product);
    }

    response(true, "Productos encontrados", Value::Array(result))
}

async fn discounts_for_product(pool: &SqlitePool, product_id: &str) -> Result<Vec<Value>, String> {
    let discounts = sqlx::query_as::<_, DiscountRow>(
        "SELECT discounts.* \
         FROM discounts \
         JOIN products_discounts ON discounts.id = products_discounts.id_discount \
         WHERE products_discounts.id_product = ?",
    )
    .bind(product_id)
    .fetch_all(pool)
    .await
    .map_err(|error| error.to_string())?;

    discounts
        .into_iter()
        .map(|discount| discount.into_json().map_err(|error| error.to_string()))
        .collect()
}

#[tauri::command]
pub async fn create_product(product: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(create_product_record(pool.inner(), product).await)
}

async fn create_product_record(pool: &SqlitePool, product: Value) -> Value {
    let Some(mut product) = product.as_object().cloned() else {
        return response(
            false,
            "Error al crear el producto",
            json!("Payload inválido"),
        );
    };

    if let Some(barcode) = product.get("barcode").filter(|barcode| is_truthy(barcode)) {
        let barcode = SqliteValue::from_json(barcode);
        let mut query =
            QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM products WHERE barcode = ");
        barcode.push_bind(&mut query);
        let existing: Result<i64, sqlx::Error> = query.build_query_scalar().fetch_one(pool).await;

        match existing {
            Ok(count) if count > 0 => {
                return response(
                    false,
                    "Ya existe un producto con el mismo código de barras",
                    Value::Null,
                )
            }
            Ok(_) => {}
            Err(error) => {
                return response(
                    false,
                    "Error al crear el producto",
                    json!(error.to_string()),
                )
            }
        }
    }

    if let Err(error) = taxes_for_write(&mut product) {
        return response(
            false,
            "Error al crear el producto",
            json!(error.to_string()),
        );
    }

    let fields = product_fields(&product);
    if fields.is_empty() {
        return response(false, "Error al crear el producto", json!("Payload vacío"));
    }

    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO products (");
    push_column_names(&mut query, &fields);
    query.push(") VALUES (");
    for (index, (_, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        value.push_bind(&mut query);
    }
    query.push(") RETURNING *, NULL AS provider, NULL AS category");

    match query.build_query_as::<ProductRow>().fetch_one(pool).await {
        Ok(product) => response(
            true,
            "Producto creado exitosamente",
            json!([product.into_json(false, false)]),
        ),
        Err(error) => response(
            false,
            "Error al crear el producto",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn update_product(product: Value, pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(update_product_record(pool.inner(), product).await)
}

async fn update_product_record(pool: &SqlitePool, product: Value) -> Value {
    let Some(mut product) = product.as_object().cloned() else {
        return response(
            false,
            "Error al actualizar el producto",
            json!("Payload inválido"),
        );
    };
    let Some(id) = product.get("id").cloned() else {
        return response(
            false,
            "Error al actualizar el producto",
            json!("Falta el id"),
        );
    };

    if let Err(error) = taxes_for_write(&mut product) {
        return response(
            false,
            "Error al actualizar el producto",
            json!(error.to_string()),
        );
    }

    let fields = product_fields(&product);
    let mut query = QueryBuilder::<Sqlite>::new("UPDATE products SET ");
    for (index, (field, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        query.push(*field).push(" = ");
        value.push_bind(&mut query);
    }
    query.push(" WHERE id = ");
    SqliteValue::from_json(&id).push_bind(&mut query);

    match query.build().execute(pool).await {
        Ok(result) => response(
            true,
            "Producto actualizado exitosamente",
            json!(result.rows_affected()),
        ),
        Err(error) => response(
            false,
            "Error al actualizar el producto",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn delete_product(
    product_id: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(delete_product_record(pool.inner(), product_id).await)
}

async fn delete_product_record(pool: &SqlitePool, product_id: String) -> Value {
    match sqlx::query("DELETE FROM products WHERE id = ?")
        .bind(product_id)
        .execute(pool)
        .await
    {
        Ok(result) => response(
            true,
            "Producto eliminado exitosamente",
            json!(result.rows_affected()),
        ),
        Err(error) => response(
            false,
            "Error al eliminar el producto",
            json!(error.to_string()),
        ),
    }
}

fn product_fields(product: &Map<String, Value>) -> Vec<(&'static str, SqliteValue)> {
    PRODUCT_FIELDS
        .iter()
        .filter_map(|field| {
            product
                .get(*field)
                .map(|value| (*field, SqliteValue::from_json(value)))
        })
        .collect()
}

fn push_column_names(query: &mut QueryBuilder<'_, Sqlite>, fields: &[(&str, SqliteValue)]) {
    for (index, (field, _)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        query.push(*field);
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::{json, Value};
    use sqlx::SqlitePool;

    use super::{
        create_product_record, delete_product_record, list_products, update_product_record,
        ProductFilter,
    };

    const COMPANY_ID: &str = "00000000-0000-4000-8000-000000000001";
    const BRANCH_ID: &str = "00000000-0000-4000-8000-000000000002";
    const CATEGORY_ID: &str = "00000000-0000-4000-8000-000000000003";
    const PROVIDER_ID: &str = "00000000-0000-4000-8000-000000000004";
    const DISCOUNT_ID: &str = "00000000-0000-4000-8000-000000000005";

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("system time should be after the Unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-products-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    async fn add_relations(pool: &SqlitePool) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO providers (id, id_company, name) VALUES (?, ?, ?)")
            .bind(PROVIDER_ID)
            .bind(COMPANY_ID)
            .bind("Proveedor de prueba")
            .execute(pool)
            .await?;
        sqlx::query("INSERT INTO categories (id, id_company, id_branch, name) VALUES (?, ?, ?, ?)")
            .bind(CATEGORY_ID)
            .bind(COMPANY_ID)
            .bind(BRANCH_ID)
            .bind("Categoría de prueba")
            .execute(pool)
            .await?;
        sqlx::query(
            "INSERT INTO discounts (id, id_company, id_branch, value, start_date) \
             VALUES (?, ?, ?, 10, '2026-01-01')",
        )
        .bind(DISCOUNT_ID)
        .bind(COMPANY_ID)
        .bind(BRANCH_ID)
        .execute(pool)
        .await?;
        Ok(())
    }

    fn product_payload() -> Value {
        json!({
            "id_company": COMPANY_ID,
            "id_category": CATEGORY_ID,
            "id_provider": PROVIDER_ID,
            "name": "Producto de prueba",
            "sku": "TAURI-PRODUCT-TEST",
            "barcode": "TAURI-BARCODE-TEST",
            "description": "Fixture para validar Productos",
            "unit_measurement": "piece",
            "is_bulk": false,
            "unlimited_stock": false,
            "stock": 12,
            "stock_minimum": 2,
            "purchase_price": 1000,
            "selling_price": 1500,
            "taxes": [{"identifier": "002-1", "code": "002"}],
            "is_active": true,
            "has_expiration_date": false,
            "expiration_date": null,
            "requires_quantity": false,
            "is_composite": false
        })
    }

    #[test]
    fn preserves_product_query_and_write_contracts() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            add_relations(&pool).await?;

            let created = create_product_record(&pool, product_payload()).await;
            assert_eq!(created["success"], true);
            let created_product = &created["response"][0];
            let product_id = created_product["id"]
                .as_str()
                .expect("SQLite should generate a product id")
                .to_owned();
            assert!(created_product["taxes"].is_string());
            assert_eq!(created_product["is_active"], 1);

            let all_products = list_products(&pool, ProductFilter::All, false).await;
            let product = all_products["response"]
                .as_array()
                .unwrap()
                .iter()
                .find(|product| product["id"].as_str() == Some(&product_id))
                .expect("get_products should return the inserted product");
            assert_eq!(product["taxes"][0]["identifier"], "002-1");
            assert_eq!(product["is_bulk"], false);
            assert_eq!(product["provider"], "Proveedor de prueba");
            assert_eq!(product["category"], "Categoría de prueba");

            sqlx::query("INSERT INTO products_discounts (id_product, id_discount) VALUES (?, ?)")
                .bind(&product_id)
                .bind(DISCOUNT_ID)
                .execute(&pool)
                .await?;

            let active = list_products(&pool, ProductFilter::Active, true).await;
            let active_product = active["response"]
                .as_array()
                .unwrap()
                .iter()
                .find(|product| product["id"].as_str() == Some(&product_id))
                .expect("get_active_products should return active product");
            assert_eq!(active_product["discounts"][0]["id"], DISCOUNT_ID);
            assert_eq!(active_product["discounts"][0]["schedule"], json!([]));

            let by_category =
                list_products(&pool, ProductFilter::Category(CATEGORY_ID.to_owned()), true).await;
            assert_eq!(by_category["response"].as_array().unwrap().len(), 1);

            let duplicate = create_product_record(&pool, product_payload()).await;
            assert_eq!(duplicate["success"], false);
            assert_eq!(
                duplicate["message"],
                "Ya existe un producto con el mismo código de barras"
            );

            let mut updated_payload = product_payload();
            updated_payload["id"] = json!(product_id);
            updated_payload["name"] = json!("Producto actualizado");
            let updated = update_product_record(&pool, updated_payload).await;
            assert_eq!(updated["success"], true);
            assert_eq!(updated["response"], 1);
            let updated_name: String = sqlx::query_scalar("SELECT name FROM products WHERE id = ?")
                .bind(&product_id)
                .fetch_one(&pool)
                .await?;
            assert_eq!(updated_name, "Producto actualizado");

            let deleted = delete_product_record(&pool, product_id).await;
            assert_eq!(deleted["success"], true);
            assert_eq!(deleted["response"], 1);
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("product commands should preserve their legacy payloads and responses");
    }
}
