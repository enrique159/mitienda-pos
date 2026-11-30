use sqlx::{Sqlite, SqlitePool, Transaction};

const COMPANY_ID: &str = "b2e1c1a4-8c3a-11ec-a8a3-0242ac120002";
const BRANCH_ID: &str = "b2e1c1a4-8c3a-11ec-a8a3-0242ac120004";
const SELLER_ID: &str = "b2e1c1a4-8c3a-11ec-a8a3-0242ac120005";
const TAXES_JSON: &str =
    r#"[{"identifier":"002-1","code":"002","name":"IVA","type":"tasa","value":16}]"#;
const TICKET_CONFIG_JSON: &str = r#"{"footer_info":{"thank_you_message":"Muchas gracias por su compra","business_url":"https://mitiendapos.mx"}}"#;

struct CategorySeed {
    id: &'static str,
    name: &'static str,
    description: &'static str,
}

const CATEGORIES: &[CategorySeed] = &[
    CategorySeed {
        id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129301",
        name: "Alimentos",
        description: "Productos comestibles.",
    },
    CategorySeed {
        id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129302",
        name: "Bebidas",
        description: "Refrescos, jugos y bebidas.",
    },
    CategorySeed {
        id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129303",
        name: "Aceites",
        description: "Aceites comestibles.",
    },
    CategorySeed {
        id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129304",
        name: "Panadería",
        description: "Productos de panadería.",
    },
    CategorySeed {
        id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129305",
        name: "Higiene",
        description: "Productos de higiene personal.",
    },
    CategorySeed {
        id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129306",
        name: "Limpieza",
        description: "Productos de limpieza.",
    },
    CategorySeed {
        id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129307",
        name: "Enlatados",
        description: "Productos enlatados.",
    },
];

struct ProductSeed {
    category_id: &'static str,
    provider_id: &'static str,
    name: &'static str,
    sku: &'static str,
    barcode: &'static str,
    description: &'static str,
    unit_measurement: &'static str,
    is_bulk: bool,
    unlimited_stock: bool,
    stock: i64,
    stock_minimum: i64,
    purchase_price: i64,
    selling_price: i64,
    has_expiration_date: bool,
    expiration_date: Option<&'static str>,
    requires_quantity: bool,
}

const PRODUCTS: &[ProductSeed] = &[
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129301",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120020",
        name: "Arroz Blanco",
        sku: "ARROZ001",
        barcode: "7501234567891",
        description: "Bolsa de arroz blanco de 1 kg.",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 100,
        stock_minimum: 10,
        purchase_price: 1800,
        selling_price: 2500,
        has_expiration_date: false,
        expiration_date: None,
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129301",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120020",
        name: "Frijol Negro",
        sku: "FRIJO001",
        barcode: "7501234567892",
        description: "Bolsa de frijol negro de 1 kg.",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 80,
        stock_minimum: 10,
        purchase_price: 2300,
        selling_price: 3000,
        has_expiration_date: false,
        expiration_date: None,
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129303",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120020",
        name: "Aceite Vegetal",
        sku: "ACEIT001",
        barcode: "7501234567893",
        description: "Botella de aceite vegetal de 1 litro.",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 50,
        stock_minimum: 60,
        purchase_price: 2800,
        selling_price: 3500,
        has_expiration_date: true,
        expiration_date: Some("2026-01-01"),
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129302",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120020",
        name: "Leche Entera",
        sku: "LECHE001",
        barcode: "7501234567894",
        description: "Leche entera pasteurizada de 1 litro.",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 60,
        stock_minimum: 100,
        purchase_price: 1600,
        selling_price: 2000,
        has_expiration_date: true,
        expiration_date: Some("2025-12-31"),
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129302",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120020",
        name: "Coca-Cola 600ml",
        sku: "COCA001",
        barcode: "7501234567895",
        description: "Refresco Coca-Cola de 600 ml.",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 120,
        stock_minimum: 100,
        purchase_price: 1000,
        selling_price: 1500,
        has_expiration_date: true,
        expiration_date: Some("2025-06-30"),
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129304",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120021",
        name: "Pan Blanco",
        sku: "PAN001",
        barcode: "7501234567896",
        description: "Pan blanco de caja (680 g).",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 40,
        stock_minimum: 50,
        purchase_price: 2700,
        selling_price: 3500,
        has_expiration_date: true,
        expiration_date: Some("2025-01-20"),
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129305",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120021",
        name: "Papel Higiénico (4 rollos)",
        sku: "PAPEL001",
        barcode: "7501234567897",
        description: "Paquete de 4 rollos de papel higiénico.",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 30,
        stock_minimum: 5,
        purchase_price: 3200,
        selling_price: 4200,
        has_expiration_date: false,
        expiration_date: None,
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129305",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120021",
        name: "Detergente en Polvo (1 kg)",
        sku: "DETER001",
        barcode: "7501234567898",
        description: "Detergente en polvo multiusos de 1 kg.",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 25,
        stock_minimum: 5,
        purchase_price: 4000,
        selling_price: 5500,
        has_expiration_date: false,
        expiration_date: None,
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129302",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120021",
        name: "Café Soluble",
        sku: "CAFE001",
        barcode: "7501234567899",
        description: "Frasco de café soluble (200 g).",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 15,
        stock_minimum: 3,
        purchase_price: 8500,
        selling_price: 10000,
        has_expiration_date: true,
        expiration_date: Some("2025-10-10"),
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129307",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120021",
        name: "Atún en Lata",
        sku: "ATUN001",
        barcode: "7501234567890",
        description: "Lata de atún en agua (140 g).",
        unit_measurement: "piece",
        is_bulk: false,
        unlimited_stock: false,
        stock: 50,
        stock_minimum: 10,
        purchase_price: 1800,
        selling_price: 2500,
        has_expiration_date: true,
        expiration_date: Some("2025-12-31"),
        requires_quantity: false,
    },
    ProductSeed {
        category_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac129301",
        provider_id: "b2e1c1a4-8c3a-11ec-a8a3-0242ac120021",
        name: "Frijol a granel",
        sku: "FRIJO002",
        barcode: "7501234548596",
        description: "Frijol a granel (1 kg).",
        unit_measurement: "kg",
        is_bulk: true,
        unlimited_stock: false,
        stock: 100,
        stock_minimum: 10,
        purchase_price: 2300,
        selling_price: 3000,
        has_expiration_date: false,
        expiration_date: None,
        requires_quantity: true,
    },
];

pub(super) async fn seed(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;

    seed_configuration(&mut transaction).await?;
    seed_user_and_company(&mut transaction).await?;
    seed_branch_seller_and_categories(&mut transaction).await?;
    seed_providers(&mut transaction).await?;
    seed_products(&mut transaction).await?;
    seed_customer(&mut transaction).await?;

    transaction.commit().await
}

async fn seed_configuration(transaction: &mut Transaction<'_, Sqlite>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO configuration (configured, mode, enable_sync) VALUES (1, 'offline', 0)",
    )
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn seed_user_and_company(
    transaction: &mut Transaction<'_, Sqlite>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO users (id, name, email, password, account_type) \
         VALUES (?, ?, ?, ?, 'business')",
    )
    .bind("d4e5f6a7-8c3b-11ec-a8a3-0242ac120003")
    .bind("Enrique Marin Hirales")
    .bind("enrique.marin.h@hotmail.com")
    .bind("123456")
    .execute(&mut **transaction)
    .await?;

    sqlx::query(
        "INSERT INTO company \
         (id, id_user, trade_name, legal_name, tax_id, email, phone, fiscal_address, \
          postal_code, neighborhood, municipality, state, country, business_type, \
          business_description, ai_enabled) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0)",
    )
    .bind(COMPANY_ID)
    .bind("d4e5f6a7-8c3b-11ec-a8a3-0242ac120003")
    .bind("Mi Tiendita")
    .bind("Mi Tiendita S.A. de C.V.")
    .bind("MITI840101XYZ")
    .bind("contacto@mitiendita.com")
    .bind("555-123-4567")
    .bind("Calle Principal #123")
    .bind(12345_i64)
    .bind("Centro")
    .bind("La Paz")
    .bind("Baja California Sur")
    .bind("México")
    .bind("convenience_store")
    .bind("Una tienda de abarrotes local con productos básicos.")
    .execute(&mut **transaction)
    .await?;

    Ok(())
}

async fn seed_branch_seller_and_categories(
    transaction: &mut Transaction<'_, Sqlite>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO branches \
         (id, id_company, branch_name, branch_alias, is_main, pin_enabled, pin, logo, \
          ticket_config, timezone, pin_cancel_sale_required) \
         VALUES (?, ?, ?, ?, 1, 1, ?, NULL, ?, ?, 1)",
    )
    .bind(BRANCH_ID)
    .bind(COMPANY_ID)
    .bind("Sucursal Principal")
    .bind("MITI")
    .bind("1234")
    .bind(TICKET_CONFIG_JSON)
    .bind("America/Mazatlan")
    .execute(&mut **transaction)
    .await?;

    sqlx::query(
        "INSERT INTO sellers (id, id_company, name, pin, permissions, status) \
         VALUES (?, ?, ?, ?, ?, 'active')",
    )
    .bind(SELLER_ID)
    .bind(COMPANY_ID)
    .bind("Juan Perez")
    .bind("1234")
    .bind(536_870_911_i64)
    .execute(&mut **transaction)
    .await?;

    sqlx::query("INSERT INTO branches_sellers (id_branch, id_seller) VALUES (?, ?)")
        .bind(BRANCH_ID)
        .bind(SELLER_ID)
        .execute(&mut **transaction)
        .await?;

    for category in CATEGORIES {
        sqlx::query(
            "INSERT INTO categories (id, id_company, id_branch, name, description, status) \
             VALUES (?, ?, ?, ?, ?, 'active')",
        )
        .bind(category.id)
        .bind(COMPANY_ID)
        .bind(BRANCH_ID)
        .bind(category.name)
        .bind(category.description)
        .execute(&mut **transaction)
        .await?;
    }

    Ok(())
}

async fn seed_providers(transaction: &mut Transaction<'_, Sqlite>) -> Result<(), sqlx::Error> {
    for (id, name, contact_name, email) in [
        (
            "b2e1c1a4-8c3a-11ec-a8a3-0242ac120020",
            "Proveedor 1",
            "Contacto 1",
            "contacto1@mail.com",
        ),
        (
            "b2e1c1a4-8c3a-11ec-a8a3-0242ac120021",
            "Proveedor 2",
            "Contacto 2",
            "contacto2@mail.com",
        ),
    ] {
        sqlx::query(
            "INSERT INTO providers \
             (id, id_company, name, contact_name, email, phone, address, website, tax_id, notes) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(COMPANY_ID)
        .bind(name)
        .bind(contact_name)
        .bind(email)
        .bind("5551234567")
        .bind("Calle Principal #123, Centro")
        .bind("https://www.proveedor1.com")
        .bind("PRO123456789")
        .bind("Notas del proveedor")
        .execute(&mut **transaction)
        .await?;
    }

    Ok(())
}

async fn seed_products(transaction: &mut Transaction<'_, Sqlite>) -> Result<(), sqlx::Error> {
    for product in PRODUCTS {
        sqlx::query(
            "INSERT INTO products \
             (id_company, id_category, id_provider, name, sku, barcode, description, \
              unit_measurement, is_bulk, unlimited_stock, stock, stock_minimum, \
              purchase_price, selling_price, taxes, is_active, has_expiration_date, \
              expiration_date, requires_quantity, is_composite) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?, ?, 0)",
        )
        .bind(COMPANY_ID)
        .bind(product.category_id)
        .bind(product.provider_id)
        .bind(product.name)
        .bind(product.sku)
        .bind(product.barcode)
        .bind(product.description)
        .bind(product.unit_measurement)
        .bind(product.is_bulk)
        .bind(product.unlimited_stock)
        .bind(product.stock)
        .bind(product.stock_minimum)
        .bind(product.purchase_price)
        .bind(product.selling_price)
        .bind(TAXES_JSON)
        .bind(product.has_expiration_date)
        .bind(product.expiration_date)
        .bind(product.requires_quantity)
        .execute(&mut **transaction)
        .await?;
    }

    Ok(())
}

async fn seed_customer(transaction: &mut Transaction<'_, Sqlite>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO customers \
         (id_company, name, rfc, email, phone, address, has_credit, credit_limit, payment_due_date) \
         VALUES (?, ?, ?, ?, ?, ?, 1, 100000, strftime('%d', datetime('now', 'localtime', '+10 days')))",
    )
    .bind(COMPANY_ID)
    .bind("Jose Eduardo Ezpinosa")
    .bind("EJIE840101123")
    .bind("jose@mail.com")
    .bind("5551234567")
    .bind("Calle Principal #123, Centro")
    .execute(&mut **transaction)
    .await?;

    Ok(())
}
