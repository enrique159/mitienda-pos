-- Port of packages/app/database/schemas/*.cjs. Keep legacy names, defaults,
-- enum checks, unique indexes, and foreign-key declarations unchanged.

CREATE TABLE IF NOT EXISTS `configuration` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `configured` BOOLEAN DEFAULT '0',
    `token` TEXT DEFAULT NULL,
    `mode` TEXT CHECK (`mode` IN ('offline', 'business')) DEFAULT 'offline',
    `default_printer` VARCHAR(255) DEFAULT NULL,
    `enable_sync` BOOLEAN DEFAULT '0',
    `last_sync` DATETIME,
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `users` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `name` VARCHAR(255),
    `email` VARCHAR(255),
    `password` VARCHAR(255),
    `account_type` TEXT CHECK (`account_type` IN ('offline', 'business')) DEFAULT 'offline',
    `status` TEXT CHECK (`status` IN ('active', 'inactive')) DEFAULT 'active',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `company` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_user` CHAR(36) NOT NULL,
    `trade_name` VARCHAR(255) NOT NULL,
    `legal_name` VARCHAR(255) NOT NULL,
    `tax_id` VARCHAR(255) NOT NULL,
    `email` VARCHAR(255) NOT NULL,
    `phone` VARCHAR(255) NOT NULL,
    `fiscal_address` VARCHAR(255) NOT NULL,
    `postal_code` INTEGER NOT NULL,
    `neighborhood` VARCHAR(255) NOT NULL,
    `municipality` VARCHAR(255) NOT NULL,
    `state` VARCHAR(255) NOT NULL,
    `country` VARCHAR(255) NOT NULL DEFAULT 'México',
    `business_type` TEXT CHECK (`business_type` IN ('convenience_store', 'clothing_store', 'hardware_store', 'pharmacy', 'restaurant', 'electronics_store', 'bookstore', 'grocery_store', 'bakery', 'other')) NOT NULL DEFAULT 'convenience_store',
    `business_description` VARCHAR(255),
    `default_currency` VARCHAR(255) NOT NULL DEFAULT 'MXN',
    `default_tax` INTEGER NOT NULL DEFAULT '16',
    `voucher_type` VARCHAR(255) NOT NULL DEFAULT 'Ingreso',
    `default_payment_method` VARCHAR(255) NOT NULL DEFAULT 'PUE',
    `default_payment_form` VARCHAR(255) NOT NULL DEFAULT '01',
    `ai_enabled` BOOLEAN NOT NULL DEFAULT '0',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_user`) REFERENCES `users` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `branches` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `branch_name` VARCHAR(255) NOT NULL,
    `branch_alias` VARCHAR(255) NOT NULL,
    `is_main` BOOLEAN NOT NULL DEFAULT '0',
    `pin_enabled` BOOLEAN NOT NULL DEFAULT '0',
    `pin` VARCHAR(255),
    `logo` VARCHAR(255),
    `ticket_config` JSON NOT NULL DEFAULT '{}',
    `timezone` VARCHAR(255) NOT NULL DEFAULT 'America/Mexico_City',
    `pin_cancel_sale_required` BOOLEAN NOT NULL DEFAULT '0',
    `pin_cancel_sale` VARCHAR(255) DEFAULT '1234',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `sellers` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `name` VARCHAR(255),
    `pin` VARCHAR(255),
    `permissions` BIGINT,
    `status` TEXT CHECK (`status` IN ('active', 'inactive', 'deleted')) DEFAULT 'active',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `branches_sellers` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_branch` CHAR(36) NOT NULL,
    `id_seller` CHAR(36) NOT NULL,
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (`id_branch`) REFERENCES `branches` (`id`),
    FOREIGN KEY (`id_seller`) REFERENCES `sellers` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `categories` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `id_branch` CHAR(36) NOT NULL,
    `name` VARCHAR(255) NOT NULL,
    `description` VARCHAR(255),
    `status` TEXT CHECK (`status` IN ('active', 'inactive')) NOT NULL DEFAULT 'active',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    FOREIGN KEY (`id_branch`) REFERENCES `branches` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `providers` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `name` VARCHAR(255) NOT NULL,
    `contact_name` VARCHAR(255),
    `email` VARCHAR(255),
    `phone` VARCHAR(255),
    `address` VARCHAR(255),
    `website` VARCHAR(255),
    `tax_id` VARCHAR(255),
    `notes` TEXT,
    `status` TEXT CHECK (`status` IN ('active', 'inactive')) DEFAULT 'active',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `products` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `id_category` CHAR(36) NOT NULL,
    `id_provider` CHAR(36) NOT NULL,
    `name` VARCHAR(255) NOT NULL,
    `sku` VARCHAR(255) NOT NULL,
    `barcode` VARCHAR(255),
    `description` VARCHAR(255),
    `unit_measurement` TEXT CHECK (`unit_measurement` IN ('piece', 'kg', 'g', 'liter', 'ml', 'box', 'other')) NOT NULL,
    `is_bulk` BOOLEAN DEFAULT '0',
    `unlimited_stock` BOOLEAN DEFAULT '1',
    `stock` INTEGER DEFAULT NULL,
    `stock_minimum` INTEGER DEFAULT NULL,
    `purchase_price` INTEGER DEFAULT NULL,
    `selling_price` INTEGER NOT NULL DEFAULT '0',
    `taxes` JSON DEFAULT '[]',
    `is_active` BOOLEAN NOT NULL DEFAULT '1',
    `has_expiration_date` BOOLEAN NOT NULL DEFAULT '0',
    `expiration_date` DATE,
    `requires_quantity` BOOLEAN DEFAULT '0',
    `is_composite` BOOLEAN NOT NULL DEFAULT '0',
    `status` TEXT CHECK (`status` IN ('active', 'inactive')) NOT NULL DEFAULT 'active',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    FOREIGN KEY (`id_category`) REFERENCES `categories` (`id`),
    FOREIGN KEY (`id_provider`) REFERENCES `providers` (`id`),
    PRIMARY KEY (`id`)
);
CREATE UNIQUE INDEX IF NOT EXISTS `products_sku_unique` ON `products` (`sku`);

CREATE TABLE IF NOT EXISTS `discounts` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `id_branch` CHAR(36) NOT NULL,
    `description` VARCHAR(255),
    `type` TEXT CHECK (`type` IN ('percentage', 'amount')) NOT NULL DEFAULT 'percentage',
    `value` FLOAT NOT NULL,
    `condition_quantity` INTEGER DEFAULT NULL,
    `discount_for_one` BOOLEAN DEFAULT '1',
    `start_date` DATE NOT NULL,
    `end_date` DATE,
    `schedule` JSON DEFAULT NULL,
    `status` TEXT CHECK (`status` IN ('active', 'inactive')) NOT NULL DEFAULT 'active',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    FOREIGN KEY (`id_branch`) REFERENCES `branches` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `products_discounts` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_product` CHAR(36) NOT NULL,
    `id_discount` CHAR(36) NOT NULL,
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (`id_product`) REFERENCES `products` (`id`),
    FOREIGN KEY (`id_discount`) REFERENCES `discounts` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `purchase_orders` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `id_branch` CHAR(36) NOT NULL,
    `id_provider` CHAR(36) NOT NULL,
    `id_seller` CHAR(36) NOT NULL,
    `status` TEXT CHECK (`status` IN ('draft', 'sent', 'received', 'completed', 'cancelled', 'has_issues')) DEFAULT 'draft',
    `notes` TEXT,
    `ordered_at` DATETIME,
    `received_at` DATETIME,
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    FOREIGN KEY (`id_branch`) REFERENCES `branches` (`id`),
    FOREIGN KEY (`id_provider`) REFERENCES `providers` (`id`),
    FOREIGN KEY (`id_seller`) REFERENCES `sellers` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `purchase_order_items` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_purchase_order` CHAR(36) NOT NULL,
    `id_product` CHAR(36) NOT NULL,
    `quantity_ordered` INTEGER NOT NULL,
    `quantity_received` INTEGER DEFAULT '0',
    `incidence` VARCHAR(255) DEFAULT '',
    `note` TEXT,
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_purchase_order`) REFERENCES `purchase_orders` (`id`),
    FOREIGN KEY (`id_product`) REFERENCES `products` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `taxes` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `code` VARCHAR(255),
    `identifier` VARCHAR(255) NOT NULL,
    `name` VARCHAR(255),
    `type` TEXT CHECK (`type` IN ('tasa', 'cuota', 'exento')) NOT NULL DEFAULT 'tasa',
    `value` INTEGER DEFAULT NULL,
    `transferred` BOOLEAN DEFAULT '0',
    `withheld` BOOLEAN DEFAULT '0',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    PRIMARY KEY (`id`)
);
CREATE UNIQUE INDEX IF NOT EXISTS `taxes_identifier_unique` ON `taxes` (`identifier`);

CREATE TABLE IF NOT EXISTS `cash_registers` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `id_branch` CHAR(36) NOT NULL,
    `id_user_opening` CHAR(36) NOT NULL,
    `id_user_closing` CHAR(36),
    `opening_amount` INTEGER NOT NULL DEFAULT '0',
    `opening_date` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `closing_date` DATETIME,
    `synced_opening_at` DATETIME,
    `synced_closing_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    FOREIGN KEY (`id_branch`) REFERENCES `branches` (`id`),
    FOREIGN KEY (`id_user_opening`) REFERENCES `users` (`id`),
    FOREIGN KEY (`id_user_closing`) REFERENCES `users` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `cash_movements` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_cash_register` CHAR(36) NOT NULL,
    `id_seller` CHAR(36) NOT NULL,
    `amount` INTEGER NOT NULL,
    `type` TEXT CHECK (`type` IN ('income', 'withdraw')) NOT NULL,
    `reason` VARCHAR(255) NOT NULL,
    `description` VARCHAR(255),
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_cash_register`) REFERENCES `cash_registers` (`id`),
    FOREIGN KEY (`id_seller`) REFERENCES `sellers` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `cash_register_audits` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_cash_register` CHAR(36) NOT NULL,
    `id_user` CHAR(36) NOT NULL,
    `cash_amount` INTEGER NOT NULL DEFAULT '0',
    `card_amount` INTEGER NOT NULL DEFAULT '0',
    `transfer_amount` INTEGER NOT NULL DEFAULT '0',
    `other_amount` INTEGER NOT NULL DEFAULT '0',
    `income` INTEGER NOT NULL DEFAULT '0',
    `withdraw` INTEGER NOT NULL DEFAULT '0',
    `total_amount` INTEGER NOT NULL DEFAULT '0',
    `balance` INTEGER NOT NULL DEFAULT '0',
    `difference` INTEGER NOT NULL DEFAULT '0',
    `cash_breakdown` JSON DEFAULT NULL,
    `card_breakdown` INTEGER DEFAULT '0',
    `count_sales` INTEGER NOT NULL DEFAULT '0',
    `count_movements` INTEGER NOT NULL DEFAULT '0',
    `closure` TEXT CHECK (`closure` IN ('partial', 'full')) NOT NULL,
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_cash_register`) REFERENCES `cash_registers` (`id`),
    FOREIGN KEY (`id_user`) REFERENCES `users` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `customers` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `name` VARCHAR(255) NOT NULL,
    `rfc` VARCHAR(255),
    `email` VARCHAR(255),
    `phone` VARCHAR(255),
    `address` VARCHAR(255),
    `has_credit` BOOLEAN DEFAULT '0',
    `credit_limit` INTEGER DEFAULT '0',
    `payment_due_date` VARCHAR(255) DEFAULT NULL,
    `status` TEXT CHECK (`status` IN ('active', 'inactive')) NOT NULL DEFAULT 'active',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    PRIMARY KEY (`id`)
);
CREATE UNIQUE INDEX IF NOT EXISTS `customers_rfc_unique` ON `customers` (`rfc`);
CREATE UNIQUE INDEX IF NOT EXISTS `customers_email_unique` ON `customers` (`email`);

CREATE TABLE IF NOT EXISTS `sales` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `id_branch` CHAR(36) NOT NULL,
    `id_seller` CHAR(36) NOT NULL,
    `id_cash_register` CHAR(36) NOT NULL,
    `id_customer` CHAR(36),
    `folio` VARCHAR(255) NOT NULL,
    `subtotal` INTEGER NOT NULL DEFAULT '0',
    `total` INTEGER NOT NULL DEFAULT '0',
    `amount_paid` INTEGER NOT NULL DEFAULT '0',
    `balance_due` INTEGER NOT NULL DEFAULT '0',
    `discount` INTEGER NOT NULL DEFAULT '0',
    `tax` INTEGER NOT NULL DEFAULT '0',
    `on_trust` BOOLEAN DEFAULT '0',
    `due_date` DATETIME,
    `status` TEXT CHECK (`status` IN ('pending', 'partially_paid', 'paid', 'rejected', 'deleted', 'refunded')) NOT NULL DEFAULT 'pending',
    `customer_notes` VARCHAR(255),
    `cancellation_reason` VARCHAR(255),
    `is_ticket_printed` BOOLEAN DEFAULT '1',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    FOREIGN KEY (`id_branch`) REFERENCES `branches` (`id`),
    FOREIGN KEY (`id_seller`) REFERENCES `sellers` (`id`),
    FOREIGN KEY (`id_cash_register`) REFERENCES `cash_registers` (`id`),
    FOREIGN KEY (`id_customer`) REFERENCES `customers` (`id`),
    PRIMARY KEY (`id`)
);
CREATE UNIQUE INDEX IF NOT EXISTS `sales_folio_unique` ON `sales` (`folio`);

CREATE TABLE IF NOT EXISTS `sale_details` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_sale` CHAR(36) NOT NULL,
    `id_product` CHAR(36) NOT NULL,
    `product_name` VARCHAR(255) NOT NULL,
    `quantity` INTEGER NOT NULL,
    `selling_price` INTEGER NOT NULL,
    `tax_amount` INTEGER NOT NULL,
    `taxes` JSON DEFAULT '[]',
    `discount` INTEGER DEFAULT '0',
    `total` INTEGER NOT NULL,
    `profit` INTEGER NOT NULL,
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_sale`) REFERENCES `sales` (`id`),
    FOREIGN KEY (`id_product`) REFERENCES `products` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `sale_payments` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_sale` CHAR(36) NOT NULL,
    `payment_method` TEXT CHECK (`payment_method` IN ('cash', 'card', 'transfer', 'other')) NOT NULL,
    `amount` INTEGER NOT NULL,
    `change` INTEGER DEFAULT '0',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_sale`) REFERENCES `sales` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `ai_models` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `name` VARCHAR(255) NOT NULL,
    `model` VARCHAR(255) NOT NULL,
    `api_key` VARCHAR(255) NOT NULL,
    `status` TEXT CHECK (`status` IN ('active', 'inactive')) NOT NULL DEFAULT 'active',
    `default` BOOLEAN NOT NULL DEFAULT '0',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `company` (`id`),
    PRIMARY KEY (`id`)
);

-- Preserve the legacy misspelling and the unresolved `companies.id` reference.
CREATE TABLE IF NOT EXISTS `iventories` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_company` CHAR(36) NOT NULL,
    `id_branch` CHAR(36) NOT NULL,
    `id_supervisor` CHAR(36) NULL,
    `date` DATE NULL,
    `started_at` DATE NULL,
    `ended_at` DATE NULL,
    `id_seller_init` CHAR(36) NULL,
    `id_seller_end` CHAR(36) NULL,
    `status` TEXT CHECK (`status` IN ('draft', 'pending', 'started', 'completed', 'cancelled')) DEFAULT 'draft',
    `notes` TEXT NULL,
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_company`) REFERENCES `companies` (`id`),
    FOREIGN KEY (`id_branch`) REFERENCES `branches` (`id`),
    FOREIGN KEY (`id_supervisor`) REFERENCES `sellers` (`id`),
    FOREIGN KEY (`id_seller_init`) REFERENCES `sellers` (`id`),
    FOREIGN KEY (`id_seller_end`) REFERENCES `sellers` (`id`),
    PRIMARY KEY (`id`)
);

CREATE TABLE IF NOT EXISTS `inventory_items` (
    `id` CHAR(36) DEFAULT (lower(hex(randomblob(4))) || '-' || lower(hex(randomblob(2))) || '-4' || substr(lower(hex(randomblob(2))), 2) || '-' || substr('89ab', abs(random()) % 4 + 1, 1) || substr(lower(hex(randomblob(2))), 2) || '-' || lower(hex(randomblob(6)))),
    `id_inventory` CHAR(36) NOT NULL,
    `id_product` CHAR(36) NOT NULL,
    `counted_quantity` INTEGER NOT NULL,
    `registered_quantity` INTEGER NOT NULL,
    `incidence` VARCHAR(255) NOT NULL,
    `note` VARCHAR(255) NULL DEFAULT '',
    `created_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `updated_at` DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
    `synced_at` DATETIME,
    FOREIGN KEY (`id_inventory`) REFERENCES `iventories` (`id`),
    FOREIGN KEY (`id_product`) REFERENCES `products` (`id`),
    PRIMARY KEY (`id`)
);
