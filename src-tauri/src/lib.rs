mod ai_models;
mod branches;
mod cash;
mod categories;
mod company;
mod configuration;
mod customers;
pub(crate) mod database;
mod database_commands;
mod discounts;
mod json_sql;
mod products;
mod providers;
mod purchase_orders;
mod remote;
mod sales;
mod sellers;
mod system;
mod taxes;

use std::path::PathBuf;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_thermal_printer::init())
        .plugin(tauri_plugin_power_monitor::init())
        .setup(|app| {
            let database_path = match std::env::var_os("MITIENDA_DB_PATH") {
                Some(path) if !path.is_empty() => PathBuf::from(path),
                _ => app.path().home_dir()?.join(".db").join("mitienda.sqlite"),
            };
            let pool = tauri::async_runtime::block_on(database::connect(database_path))?;
            app.manage(pool);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            categories::get_categories,
            categories::create_category,
            categories::update_category,
            categories::delete_category,
            ai_models::get_ai_models,
            ai_models::get_ai_model_by_id,
            ai_models::create_ai_model,
            ai_models::update_ai_model,
            ai_models::delete_ai_model,
            ai_models::update_ai_model_status,
            ai_models::set_default_ai_model,
            branches::get_branch_info,
            branches::get_branch_logo_data,
            branches::get_branches_by_email,
            branches::set_branch_logo,
            company::get_company,
            company::get_pos_company,
            configuration::initial_configuration,
            configuration::get_configuration,
            configuration::set_default_printer,
            configuration::create_configuration,
            configuration::update_configuration,
            cash::get_cash_register_active,
            cash::get_current_cash_register_state,
            cash::create_cash_register,
            cash::create_cash_register_audit,
            cash::get_cash_register_audits,
            cash::create_cash_movement,
            cash::get_movements_in_turn,
            customers::get_customers,
            customers::create_customer,
            customers::update_customer,
            customers::delete_customer,
            discounts::get_discounts,
            discounts::get_active_discounts,
            discounts::create_discount,
            discounts::update_discount,
            discounts::delete_discount,
            discounts::get_discount_products,
            discounts::create_discount_product,
            products::get_products,
            products::get_active_products,
            products::get_products_by_category,
            products::create_product,
            products::update_product,
            products::delete_product,
            purchase_orders::get_purchase_orders,
            purchase_orders::create_purchase_order,
            purchase_orders::update_purchase_order,
            purchase_orders::update_purchase_order_item,
            purchase_orders::update_purchase_order_items,
            purchase_orders::update_purchase_order_status,
            purchase_orders::update_purchase_order_draft_items,
            purchase_orders::delete_purchase_order,
            providers::get_providers,
            providers::get_provider_by_id,
            providers::create_provider,
            providers::update_provider,
            providers::delete_provider,
            sellers::create_seller,
            sellers::update_seller,
            sellers::update_permissions_seller,
            sellers::delete_seller_by_id,
            sellers::start_session,
            sellers::close_session,
            sellers::get_sellers,
            sellers::get_all_sellers,
            sellers::get_pos_sellers,
            sales::create_sale,
            sales::get_sales,
            sales::get_sales_in_turn,
            sales::generate_sale_folio,
            taxes::get_taxes,
            taxes::create_tax,
            taxes::delete_tax,
            database_commands::clear_database,
            system::get_version,
            system::open_external_link,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mitienda POS")
}
