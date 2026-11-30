use serde_json::{json, Map, Value};
use sqlx::{sqlite::Sqlite, FromRow, QueryBuilder, Row, SqlitePool};
use tauri::State;

use crate::json_sql::{object, push_bind, response, set_column_names};

const CASH_REGISTER_FIELDS: &[&str] = &[
    "id",
    "id_company",
    "id_branch",
    "id_user_opening",
    "id_user_closing",
    "opening_amount",
    "opening_date",
    "closing_date",
    "synced_opening_at",
    "synced_closing_at",
];
const MOVEMENT_FIELDS: &[&str] = &[
    "id",
    "id_cash_register",
    "id_seller",
    "amount",
    "type",
    "reason",
    "description",
    "created_at",
    "synced_at",
];
const AUDIT_FIELDS: &[&str] = &[
    "id",
    "id_cash_register",
    "id_user",
    "cash_amount",
    "card_amount",
    "transfer_amount",
    "other_amount",
    "income",
    "withdraw",
    "total_amount",
    "balance",
    "cash_breakdown",
    "card_breakdown",
    "count_sales",
    "count_movements",
    "closure",
    "created_at",
    "updated_at",
    "synced_at",
];

#[derive(FromRow)]
struct CashRegisterRow {
    id: String,
    id_company: String,
    id_branch: String,
    id_user_opening: String,
    id_user_closing: Option<String>,
    opening_amount: i64,
    opening_date: String,
    closing_date: Option<String>,
    synced_opening_at: Option<String>,
    synced_closing_at: Option<String>,
    open_user_name: Option<String>,
    close_user_name: Option<String>,
}

impl CashRegisterRow {
    fn into_json(self) -> Value {
        json!({
            "id": self.id,
            "id_company": self.id_company,
            "id_branch": self.id_branch,
            "id_user_opening": self.id_user_opening,
            "id_user_closing": self.id_user_closing,
            "opening_amount": self.opening_amount,
            "opening_date": self.opening_date,
            "closing_date": self.closing_date,
            "synced_opening_at": self.synced_opening_at,
            "synced_closing_at": self.synced_closing_at,
            "open_user_name": self.open_user_name,
            "close_user_name": self.close_user_name,
        })
    }
}

#[derive(FromRow)]
struct CashMovementRow {
    id: String,
    id_cash_register: String,
    id_seller: String,
    amount: i64,
    r#type: String,
    reason: String,
    description: Option<String>,
    created_at: String,
    synced_at: Option<String>,
    seller_name: Option<String>,
    seller_pin: Option<String>,
    seller_permissions: Option<i64>,
    seller_status: Option<String>,
    seller_company: Option<String>,
    seller_created_at: Option<String>,
    seller_updated_at: Option<String>,
    seller_synced_at: Option<String>,
}

impl CashMovementRow {
    fn into_json(self) -> Value {
        let seller = self.seller_name.map(|name| {
            json!({
                "id": self.id_seller,
                "id_company": self.seller_company,
                "name": name,
                "pin": self.seller_pin,
                "permissions": self.seller_permissions,
                "status": self.seller_status,
                "created_at": self.seller_created_at,
                "updated_at": self.seller_updated_at,
                "synced_at": self.seller_synced_at,
            })
        });
        json!({
            "id": self.id,
            "id_cash_register": self.id_cash_register,
            "id_seller": self.id_seller,
            "amount": self.amount,
            "type": self.r#type,
            "reason": self.reason,
            "description": self.description,
            "created_at": self.created_at,
            "synced_at": self.synced_at,
            "seller": seller,
        })
    }
}

#[tauri::command]
pub async fn get_cash_register_active(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_cash_register_active_record(pool.inner()).await)
}

async fn get_cash_register_active_record(pool: &SqlitePool) -> Value {
    let sql = "SELECT cash_registers.*, open_sellers.name AS open_user_name, \
               close_sellers.name AS close_user_name \
               FROM cash_registers \
               LEFT JOIN sellers AS open_sellers ON open_sellers.id = cash_registers.id_user_opening \
               LEFT JOIN sellers AS close_sellers ON close_sellers.id = cash_registers.id_user_closing \
               WHERE cash_registers.closing_date IS NULL \
               ORDER BY cash_registers.opening_date DESC LIMIT 1";
    match sqlx::query_as::<_, CashRegisterRow>(sql)
        .fetch_optional(pool)
        .await
    {
        Ok(Some(register)) => response(
            true,
            "Caja registradora activa encontrada",
            register.into_json(),
        ),
        Ok(None) => response(
            true,
            "No se encontró caja registradora abierta",
            Value::Null,
        ),
        Err(error) => response(
            false,
            "Error al traer la caja registradora activa",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn create_cash_register(
    data: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_cash_register_record(pool.inner(), data).await)
}

async fn create_cash_register_record(pool: &SqlitePool, data: Value) -> Value {
    let data = match object(data) {
        Ok(data) => data,
        Err(error) => return error,
    };
    let fields = fields_for(&data, CASH_REGISTER_FIELDS);
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO cash_registers (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    push_values(&mut query, &fields);
    query.push(") RETURNING *, NULL AS open_user_name, NULL AS close_user_name");
    match query
        .build_query_as::<CashRegisterRow>()
        .fetch_one(pool)
        .await
    {
        Ok(register) => response(true, "Caja registradora creada", register.into_json()),
        Err(error) => response(
            false,
            "Error al crear la caja registradora",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn get_current_cash_register_state(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_current_cash_register_state_record(pool.inner()).await)
}

async fn get_current_cash_register_state_record(pool: &SqlitePool) -> Value {
    let active = get_cash_register_active_record(pool).await;
    if !active["success"].as_bool().unwrap_or(false) {
        return response(
            false,
            "Error al traer el estado actual de la caja registradora",
            Value::Null,
        );
    }
    let Some(register_id) = active["response"]["id"].as_str() else {
        return response(
            false,
            "Error al traer el estado actual de la caja registradora",
            Value::Null,
        );
    };

    let totals = match sqlx::query(
        "SELECT COUNT(*) AS total_sales, COALESCE(SUM(amount_paid), 0) AS total_amount_paid, \
         COALESCE(SUM(total), 0) AS total_sales_amount \
         FROM sales WHERE id_cash_register = ?",
    )
    .bind(register_id)
    .fetch_one(pool)
    .await
    {
        Ok(row) => row,
        Err(error) => {
            return response(
                false,
                "Error al traer el estado actual de la caja registradora",
                json!(error.to_string()),
            )
        }
    };
    let total_sales: i64 = sqlx::Row::get(&totals, "total_sales");
    let total_amount_paid: i64 = sqlx::Row::get(&totals, "total_amount_paid");
    let total_sales_amount: i64 = sqlx::Row::get(&totals, "total_sales_amount");

    let payments = match sqlx::query(
        "SELECT payment_method, COALESCE(SUM(amount), 0) AS total FROM sale_payments \
         WHERE id_sale IN (SELECT id FROM sales WHERE id_cash_register = ?) GROUP BY payment_method",
    )
    .bind(register_id)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => rows,
        Err(error) => return response(false, "Error al traer el estado actual de la caja registradora", json!(error.to_string())),
    };
    let mut payments_summary = json!({ "cash": 0, "card": 0, "transfer": 0, "other": 0 });
    for payment in payments {
        let method: String = sqlx::Row::get(&payment, "payment_method");
        let amount: i64 = sqlx::Row::get(&payment, "total");
        payments_summary[method] = json!(amount);
    }

    let movements = match sqlx::query(
        "SELECT type, COALESCE(SUM(amount), 0) AS total FROM cash_movements \
         WHERE id_cash_register = ? GROUP BY type",
    )
    .bind(register_id)
    .fetch_all(pool)
    .await
    {
        Ok(rows) => rows,
        Err(error) => {
            return response(
                false,
                "Error al traer el estado actual de la caja registradora",
                json!(error.to_string()),
            )
        }
    };
    let mut movement_summary = json!({ "income": 0, "withdraw": 0 });
    for movement in movements {
        let kind: String = sqlx::Row::get(&movement, "type");
        let amount: i64 = sqlx::Row::get(&movement, "total");
        movement_summary[kind] = json!(amount);
    }
    let total_movements: i64 =
        match sqlx::query_scalar("SELECT COUNT(*) FROM cash_movements WHERE id_cash_register = ?")
            .bind(register_id)
            .fetch_one(pool)
            .await
        {
            Ok(count) => count,
            Err(error) => {
                return response(
                    false,
                    "Error al traer el estado actual de la caja registradora",
                    json!(error.to_string()),
                )
            }
        };

    response(
        true,
        "Estado actual de la caja registradora obtenido",
        json!({
            "opening_amount": active["response"]["opening_amount"],
            "total_sales": total_sales,
            "total_amount_paid": total_amount_paid,
            "total_sales_amount": total_sales_amount,
            "payments": payments_summary,
            "movements": movement_summary,
            "total_movements": total_movements,
        }),
    )
}

#[tauri::command]
pub async fn create_cash_movement(
    data: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_cash_movement_record(pool.inner(), data).await)
}

async fn create_cash_movement_record(pool: &SqlitePool, data: Value) -> Value {
    let data = match object(data) {
        Ok(data) => data,
        Err(error) => return error,
    };
    let fields = fields_for(&data, MOVEMENT_FIELDS);
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO cash_movements (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    push_values(&mut query, &fields);
    query.push(") RETURNING *");
    match query.build().fetch_one(pool).await {
        Ok(row) => response(
            true,
            "Movimiento de caja registradora creado",
            row_to_json(&row, MOVEMENT_FIELDS),
        ),
        Err(error) => response(
            false,
            "Error al crear el movimiento de caja registradora",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command(rename_all = "camelCase")]
pub async fn get_movements_in_turn(
    cash_register_id: String,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(get_movements_in_turn_record(pool.inner(), cash_register_id).await)
}

async fn get_movements_in_turn_record(pool: &SqlitePool, cash_register_id: String) -> Value {
    let sql = "SELECT cash_movements.*, \
               sellers.id_company AS seller_company, sellers.name AS seller_name, \
               sellers.pin AS seller_pin, sellers.permissions AS seller_permissions, \
               sellers.status AS seller_status, sellers.created_at AS seller_created_at, \
               sellers.updated_at AS seller_updated_at, sellers.synced_at AS seller_synced_at \
               FROM cash_movements LEFT JOIN sellers ON sellers.id = cash_movements.id_seller \
               WHERE cash_movements.id_cash_register = ? ORDER BY cash_movements.created_at DESC";
    match sqlx::query_as::<_, CashMovementRow>(sql)
        .bind(cash_register_id)
        .fetch_all(pool)
        .await
    {
        Ok(movements) => response(
            true,
            "Movimientos de caja registradora obtenidos",
            Value::Array(
                movements
                    .into_iter()
                    .map(CashMovementRow::into_json)
                    .collect(),
            ),
        ),
        Err(error) => response(
            false,
            "Error al obtener los movimientos de caja registradora",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn create_cash_register_audit(
    data: Value,
    pool: State<'_, SqlitePool>,
) -> Result<Value, String> {
    Ok(create_cash_register_audit_record(pool.inner(), data).await)
}

async fn create_cash_register_audit_record(pool: &SqlitePool, data: Value) -> Value {
    let mut data = match object(data) {
        Ok(data) => data,
        Err(error) => return error,
    };
    if let Some(breakdown) = data.get("cash_breakdown") {
        if breakdown.as_array().is_some_and(|items| !items.is_empty()) {
            data.insert(
                "cash_breakdown".into(),
                json!(serde_json::to_string(breakdown).unwrap_or_default()),
            );
        } else {
            data.insert("cash_breakdown".into(), Value::Null);
        }
    }
    let fields = fields_for(&data, AUDIT_FIELDS);
    let mut transaction = match pool.begin().await {
        Ok(transaction) => transaction,
        Err(error) => {
            return response(
                false,
                "Error al registrar el cierre de caja registradora",
                json!(error.to_string()),
            )
        }
    };
    let mut query = QueryBuilder::<Sqlite>::new("INSERT INTO cash_register_audits (");
    set_column_names(&mut query, &fields);
    query.push(") VALUES (");
    push_values(&mut query, &fields);
    query.push(") RETURNING *");
    let audit = match query.build().fetch_one(&mut *transaction).await {
        Ok(row) => row_to_json(&row, AUDIT_FIELDS),
        Err(error) => {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al registrar el cierre de caja registradora",
                json!(error.to_string()),
            );
        }
    };

    if data.get("closure").and_then(Value::as_str) == Some("full") {
        let update = sqlx::query(
            "UPDATE cash_registers SET id_user_closing = ?, closing_date = CURRENT_TIMESTAMP \
             WHERE id = ?",
        )
        .bind(data.get("id_user").and_then(Value::as_str))
        .bind(data.get("id_cash_register").and_then(Value::as_str))
        .execute(&mut *transaction)
        .await;
        if let Err(error) = update {
            let _ = transaction.rollback().await;
            return response(
                false,
                "Error al registrar el cierre de caja registradora",
                json!(error.to_string()),
            );
        }
    }

    match transaction.commit().await {
        Ok(()) => response(true, "Cierre de caja registradora registrado", audit),
        Err(error) => response(
            false,
            "Error al registrar el cierre de caja registradora",
            json!(error.to_string()),
        ),
    }
}

#[tauri::command]
pub async fn get_cash_register_audits(pool: State<'_, SqlitePool>) -> Result<Value, String> {
    Ok(get_cash_register_audits_record(pool.inner()).await)
}

async fn get_cash_register_audits_record(pool: &SqlitePool) -> Value {
    let sql = "SELECT cash_register_audits.*, cash_registers.opening_amount, \
               cash_registers.opening_date, seller_opening.name AS opening_user_name, \
               seller_closing.name AS closing_user_name \
               FROM cash_register_audits \
               LEFT JOIN cash_registers ON cash_register_audits.id_cash_register = cash_registers.id \
               LEFT JOIN sellers AS seller_opening ON cash_registers.id_user_opening = seller_opening.id \
               LEFT JOIN sellers AS seller_closing ON cash_register_audits.id_user = seller_closing.id \
               ORDER BY cash_register_audits.created_at DESC";
    match sqlx::query(sql).fetch_all(pool).await {
        Ok(rows) => response(
            true,
            "Cierres de caja registradoras obtenidos",
            Value::Array(rows.iter().map(|row| row_to_audit_json(row)).collect()),
        ),
        Err(error) => response(
            false,
            "Error al traer los cierres de caja registradoras",
            json!(error.to_string()),
        ),
    }
}

fn row_to_audit_json(row: &sqlx::sqlite::SqliteRow) -> Value {
    let mut value = row_to_json(row, AUDIT_FIELDS);
    if let Some(fields) = value.as_object_mut() {
        fields.insert(
            "opening_amount".into(),
            row.try_get::<Option<i64>, _>("opening_amount")
                .map_or(Value::Null, |value| {
                    value.map_or(Value::Null, |value| json!(value))
                }),
        );
        fields.insert(
            "opening_date".into(),
            row.try_get::<Option<String>, _>("opening_date")
                .map_or(Value::Null, |value| {
                    value.map_or(Value::Null, |value| json!(value))
                }),
        );
        fields.insert(
            "opening_user_name".into(),
            row.try_get::<Option<String>, _>("opening_user_name")
                .map_or(Value::Null, |value| {
                    value.map_or(Value::Null, |value| json!(value))
                }),
        );
        fields.insert(
            "closing_user_name".into(),
            row.try_get::<Option<String>, _>("closing_user_name")
                .map_or(Value::Null, |value| {
                    value.map_or(Value::Null, |value| json!(value))
                }),
        );
    }
    value
}

fn fields_for<'a>(
    data: &'a Map<String, Value>,
    allowed: &[&'static str],
) -> Vec<(&'static str, Value)> {
    allowed
        .iter()
        .filter_map(|field| data.get(*field).map(|value| (*field, value.clone())))
        .collect()
}

fn push_values(query: &mut QueryBuilder<'_, Sqlite>, fields: &[(&str, Value)]) {
    for (index, (_, value)) in fields.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        push_bind(query, value);
    }
}

fn row_to_json(row: &sqlx::sqlite::SqliteRow, columns: &[&str]) -> Value {
    let mut result = Map::new();
    for column in columns {
        let value = row.try_get::<Option<String>, _>(*column).map_or_else(
            |_| {
                row.try_get::<Option<i64>, _>(*column)
                    .map_or(Value::Null, |value| {
                        value.map_or(Value::Null, |value| json!(value))
                    })
            },
            |value| value.map_or(Value::Null, |value| json!(value)),
        );
        result.insert((*column).to_owned(), value);
    }
    Value::Object(result)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf, time::SystemTime};

    use serde_json::{json, Value};

    use super::{
        create_cash_movement_record, create_cash_register_audit_record,
        create_cash_register_record, get_cash_register_active_record,
        get_cash_register_audits_record, get_current_cash_register_state_record,
        get_movements_in_turn_record,
    };

    fn temporary_database_path() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mitienda-tauri-cash-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    #[test]
    fn register_movements_and_audits_preserve_shift_totals_and_full_close() {
        let path = temporary_database_path();
        let result = tauri::async_runtime::block_on(async {
            let pool = crate::database::connect(path.clone()).await?;
            let company = "00000000-0000-4000-8000-000000000081";
            let branch = "00000000-0000-4000-8000-000000000082";
            let seller = "00000000-0000-4000-8000-000000000083";
            sqlx::query("INSERT INTO branches (id, id_company, branch_name, branch_alias) VALUES (?, ?, ?, ?)")
                .bind(branch)
                .bind(company)
                .bind("Sucursal caja")
                .bind("CASH")
                .execute(&pool)
                .await?;
            sqlx::query("INSERT INTO sellers (id, id_company, name, pin) VALUES (?, ?, ?, ?)")
                .bind(seller)
                .bind(company)
                .bind("Vendedor caja")
                .bind("1234")
                .execute(&pool)
                .await?;
            let register = create_cash_register_record(
                &pool,
                json!({
                    "id_company": company,
                    "id_branch": branch,
                    "id_user_opening": seller,
                    "opening_amount": 12500
                }),
            )
            .await;
            assert_eq!(register["success"], true, "register failed: {register}");
            let register_id = register["response"]["id"].as_str().unwrap().to_owned();
            assert_eq!(
                get_cash_register_active_record(&pool).await["response"]["id"],
                register_id
            );

            let movement = create_cash_movement_record(
                &pool,
                json!({
                    "id_cash_register": register_id,
                    "id_seller": seller,
                    "amount": 4500,
                    "type": "income",
                    "reason": "Fondo adicional",
                    "description": "Prueba de movimiento"
                }),
            )
            .await;
            assert_eq!(movement["success"], true, "movement failed: {movement}");
            assert_eq!(
                get_movements_in_turn_record(&pool, register_id.clone()).await["response"][0]
                    ["seller"]["name"],
                "Vendedor caja"
            );
            let state = get_current_cash_register_state_record(&pool).await;
            assert_eq!(state["response"]["opening_amount"], 12500);
            assert_eq!(state["response"]["movements"]["income"], 4500);
            assert_eq!(state["response"]["total_movements"], 1);

            let audit = create_cash_register_audit_record(
                &pool,
                json!({
                    "id_cash_register": register_id,
                    "id_user": seller,
                    "cash_amount": 17000,
                    "card_amount": 0,
                    "transfer_amount": 0,
                    "other_amount": 0,
                    "income": 4500,
                    "withdraw": 0,
                    "total_amount": 17000,
                    "balance": 17000,
                    "difference": 0,
                    "cash_breakdown": [{"denomination": 500, "quantity": 34}],
                    "card_breakdown": 0,
                    "count_sales": 0,
                    "count_movements": 1,
                    "closure": "full"
                }),
            )
            .await;
            assert_eq!(audit["success"], true, "audit failed: {audit}");
            assert!(audit["response"]["cash_breakdown"].is_string());
            assert_eq!(
                get_cash_register_active_record(&pool).await["response"],
                Value::Null
            );
            assert_eq!(
                get_cash_register_audits_record(&pool).await["response"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            pool.close().await;
            Ok::<(), sqlx::Error>(())
        });
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(path.with_extension("sqlite-shm"));
        result.expect("cash register lifecycle and audits should preserve the shift contract");
    }
}
