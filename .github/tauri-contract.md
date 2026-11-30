# Contrato del backend para la migración a Tauri

Estado: contrato inicial de Fase 0, actualizado conforme avanzan las migraciones verticales (23 de octubre de 2026).

## Contrato TypeScript

La API pública base es el conjunto de exports de `src/api/electron/index.ts` (83 funciones al inventariar Fase 0). Se añadieron dos wrappers de eventos de sistema para retirar el acceso directo desde `MainLayout.vue`; sus parámetros/tipos son ahora parte del contrato común. Sus parámetros, callbacks y tipos de retorno existentes son la fuente de verdad; no duplicar firmas manualmente ni cambiar consumidores durante el port.

La forma tipada a formalizar en `src/api/backend.ts` en Fase 2 es:

```ts
export type BackendApi = typeof import('./electron')
```

El adaptador Tauri deberá exportar las mismas funciones, con los mismos nombres, firmas y comportamiento observable. Se puede comprobar con `satisfies BackendApi` al conectarlo. El tipo de respuesta compartido existente es `Response<T> = { success: boolean; message: string; response: T }` (la propiedad se llama `response`, no `data`).

## Exports públicos actuales y comandos/canales

La columna izquierda enumera **todos** los exports de `src/api/electron/index.ts`; los nombres con alias conservan el nombre público y traducen al método/canal Electron indicado.

| Módulo | API pública | Canal/método Electron actual |
|---|---|---|
| extras | `getVersion`, `openExternalLink`, `onSystemSuspend`, `onSystemResume` | `get_version`, `shell.openExternal`, evento `system-suspend`, evento `system-resume` |
| database | `clearDatabase` | `clear_database` |
| printer | `getPrinters`, `printTestTicket`, `printSaleTicket`, `printCloseCashRegisterTicket`, `printCloseCashRegisterReportTicket` | `get_printers`, `print_test_ticket`, `print_sale_ticket`, `print_close_cash_register_ticket`, `print_close_cash_register_report_ticket` |
| company | `getCompany`, `getPosCompany` | `get_company`, `get_pos_company` |
| sellers | `createSeller`, `updateSeller`, `updatePermissionsSeller`, `deleteSellerById`, `getSellers`, `getAllSellers`, `getPosSellers`, `startSession`, `closeSession` | `create_seller`, `update_seller`, `update_permissions_seller`, `delete_seller_by_id`, `get_sellers`, `get_all_sellers`, `get_pos_sellers`, `start_session`, `close_session` |
| sales | `createSale`, `getSales`, `getSalesInTurn`, `generateSaleFolio` | `create_sale`, `get_sales`, `get_sales_in_turn`, `generate_sale_folio` |
| categories | `getCategories`, `createCategory`, `updateCategory`, `deleteCategory` | `get_categories`, `create_category`, `update_category`, `delete_category` |
| products | `getProducts`, `getAllProducts`, `getProductsByCategory`, `createProduct`, `updateProduct`, `deleteProduct` | `get_active_products`, `get_products`, `get_products_by_category`, `create_product`, `update_product`, `delete_product` |
| discounts | `getDiscounts`, `createDiscount`, `updateDiscount`, `deleteDiscount`, `getDiscountProducts`, `attachProductsToDiscount` | `get_discounts`, `create_discount`, `update_discount`, `delete_discount`, `get_discount_products`, `create_discount_product` |
| taxes | `getTaxes`, `createTax`, `deleteTax` | `get_taxes`, `create_tax`, `delete_tax` |
| providers | `getProviders`, `createProvider`, `updateProvider`, `deleteProvider`, `getProviderById` | `get_providers`, `create_provider`, `update_provider`, `delete_provider`, `get_provider_by_id` |
| purchase orders | `getPurchaseOrders`, `createPurchaseOrder`, `updatePurchaseOrder`, `updatePurchaseOrderItem`, `updatePurchaseOrderItems`, `updatePurchaseOrderStatus`, `updatePurchaseOrderDraftItems`, `deletePurchaseOrder` | `get_purchase_orders`, `create_purchase_order`, `update_purchase_order`, `update_purchase_order_item`, `update_purchase_order_items`, `update_purchase_order_status`, `update_purchase_order_draft_items`, `delete_purchase_order` |
| branches | `getBranchInfo`, `setBranchLogo`, `getBranchesByEmail` | `get_branch_info`, `set_branch_logo`, `get_branches_by_email` |
| cash register | `getCashRegisterActive`, `getCurrentCashRegisterState`, `openCashRegister`, `closeCashRegister`, `getCashRegisterAudits` | `get_cash_register_active`, `get_current_cash_register_state`, `create_cash_register`, `create_cash_register_audit`, `get_cash_register_audits` |
| cash movements | `createCashMovement`, `getMovementsInTurn` | `create_cash_movement`, `get_movements_in_turn` |
| configuration | `initialConfiguration`, `getConfiguration`, `updateConfiguration`, `createConfiguration`, `exportDatabase`, `importDatabase`, `setDefaultPrinter` | `initial_configuration`, `get_configuration`, **sin implementar en Electron**, **sin implementar en Electron**, **sin implementar en Electron**, **sin implementar en Electron**, `set_default_printer` |
| customers | `getCustomers`, `createCustomer`, `updateCustomer`, `deleteCustomer` | `get_customers`, `create_customer`, `update_customer`, `delete_customer` |
| AI models | `getAiModels`, `getAiModelById`, `createAiModel`, `updateAiModel`, `deleteAiModel`, `updateAiModelStatus`, `setDefaultAiModel` | `get_ai_models`, `get_ai_model_by_id`, `create_ai_model`, `update_ai_model`, `delete_ai_model`, `update_ai_model_status`, `set_default_ai_model` |

Los wrappers conservan su estilo actual: la mayoría reciben un callback y entregan la respuesta por callback; algunos métodos existentes devuelven `Promise<Response<...>>`. En Tauri se usará `invoke` internamente y se mantendrán las firmas/comportamiento vistos por los consumidores hasta que una decisión de contrato explícita indique lo contrario. Las llamadas síncronas Electron (`getTaxes`, `getCustomers`, `getCashRegisterActive`, `getCurrentCashRegisterState`, `getCashRegisterAudits`, `generateSaleFolio`, `closeSession`) pasan a comandos asíncronos sin cambiar las funciones frontend, que ya son `async`.

## Superficie del preload no reflejada en el barrel

- `onSystemSuspend` y `onSystemResume` están expuestos por `packages/preload.cjs` y encapsulados en `src/api/electron/extras.ts`; `MainLayout.vue` no accede directamente a `window.electron`. Tauri los conecta con `tauri-plugin-power-monitor`; el adaptador conserva el retorno síncrono de limpieza pese a que el plugin registra los listeners asíncronamente. En Linux los eventos requieren systemd-logind. No se concede permiso `power-monitor:default`: solo expone el comando de consulta de batería/energía, que no se usa; los listeners de eventos no requieren permiso del plugin.
- `closeApp` y `restartApp` también se exponen en preload, pero no hay wrappers ni usos encontrados en `src/`.
- `getActiveDiscounts` se expone desde el listener de descuentos, pero no tiene wrapper ni uso encontrado en `src/`.
- `initial_sync` tiene handler en `configurationApplication.cjs`, pero no listener ni export desde preload.
- `updateConfiguration`, `createConfiguration`, `exportDatabase` e `importDatabase` sí aparecen como wrappers frontend, pero el preload/listeners y el backend Electron actual no exponen esos métodos/canales. Tauri tiene implementaciones locales para create/update configuration, pero no equivalen a una operación Electron existente; export/import siguen pendientes y no se simula paridad.
- `clearDatabase`, `getVersion` y `openExternalLink` ya están conectados al adaptador Tauri. La limpieza conserva el contrato legado y excluye `_sqlx_migrations` para no invalidar las migraciones embebidas; solo se ejecuta cuando la interfaz llama explícitamente al flujo de sincronización.
- Impresión ESC/POS está conectada mediante `tauri-plugin-thermal-printer` 2.1.4: enumeración, ticket de prueba, venta y cierre de caja se construyen como secciones de ticket y se envían a la impresora seleccionada. El plugin declara soporte desktop multiplataforma, pero no se ha probado con hardware real ni en cada sistema operativo.
- No se migró `printCloseCashRegisterReportTicket` (reporte PDF) ni la salida PDF que Electron usa cuando no hay impresora seleccionada. En estos casos Tauri devuelve un error explícito; no imprime silenciosamente en otro dispositivo ni reporta éxito falso.

## Inventario backend y dependencias

- `packages/main.cjs` inicializa la base de datos y registra 16 aplicaciones de módulos, además de las aplicaciones de base de datos e impresión.
- Módulos con IPC: `ai_models`, `branches`, `cash_movements`, `cash_register_audits`, `cash_registers`, `categories`, `company`, `configuration`, `customers`, `discounts`, `products`, `providers`, `purchase_orders`, `sales`, `sellers`, `taxes`. `inventories` contiene repositorio pero no listener/application registrados.
- Persistencia: Knex + `sqlite3`; SQLite se ubica actualmente en `~/.db/mitienda.sqlite`. La creación de tablas está en `packages/app/database/schemas/` y se ejecuta desde `database/index.cjs` al crear la base; no existe `packages/app/database/migrations/` en este checkout. Hay 24 archivos de esquemas y seeds en `database/seeds/`.
- Tauri: SQLx conecta por defecto a la misma ruta legacy, registra `SqlitePool` en el estado administrado y aplica `src-tauri/migrations/0001_legacy_schema.sql` con 24 tablas idempotentes. Solo al crear el archivo por primera vez copia el `requiredSeed` de 20 impuestos; en builds debug también puede aplicar el seed de desarrollo con `MITIENDA_SEED=true`. `MITIENDA_DB_PATH` permite apuntar a una DB aislada sin cambiar la ruta predeterminada.
- Flujo por módulo: `*Listeners.cjs` -> canal IPC -> `*Application.cjs` -> `*Repository.cjs` / `*Service.cjs` -> Knex/SQLite o `network/Http.cjs` (Axios).
- Recursos: `resources/fonts/` y `resources/images/`; la impresión genera tickets HTML, lista impresoras con APIs de Electron y emite impresión/PDF mediante `BrowserWindow`.
- `packages/app/helpers/files.cjs` es el único uso runtime encontrado de `sharp`: leer metadatos y validar dimensiones/tamaño al seleccionar JPG/PNG. `sqlite3` aparece como driver Knex, no como uso directo fuera de la configuración.
- Rutas de recursos siguen dependiendo de `app.getAppPath()` y deberán revisarse para recursos empaquetados Tauri. La ruta DB se preserva deliberadamente como `~/.db/mitienda.sqlite` en ambos backends.

## Notas de inventario

- Los módulos bajo `src/api/electron/` son los puntos de entrada importados por vistas, stores y composables; mantener sus exports durante la transición.
- La búsqueda inicial de `window.electron` encontró wrappers en `src/api/electron/` y los dos handlers de suspensión/reanudación en `MainLayout.vue`; estos últimos ya se movieron a wrappers. No se encontró un uso de `useElectron`.
- Tauri tiene shell/UI, adaptador e infraestructura Rust/SQLite. Además de Productos, se han conectado por vertical los módulos de categorías, impuestos, proveedores, descuentos, clientes, vendedores/sesiones, ventas, caja/movimientos, órdenes de compra, modelos de IA, empresa, sucursales y configuración. Las APIs nativas restantes se detallan en las notas de implementación; el conjunto todavía no equivale a paridad integral.

## Migración vertical: Productos

- Comandos Tauri registrados: `get_active_products`, `get_products`, `get_products_by_category`, `create_product`, `update_product` y `delete_product`.
- Conservan filtros, mensajes y envoltura `{ success, message, response }` del repository Electron. Las consultas activas/por categoría incluyen descuentos relacionados y las relaciones legibles `provider`/`category`; lecturas decodifican `taxes` y reproducen las banderas normalizadas (incluyendo los cuatro valores `false` que el normalizador legacy agregaba aunque no existan como columnas).
- Altas serializan `taxes`, validan barcode duplicado y devuelven el registro insertado; cambios/bajas conservan la respuesta como número de filas afectadas. No se cambió el contrato TypeScript ni se conectaron otros métodos.

## Utilidades nativas y limpieza de base

- `clear_database` limpia las tablas transaccionales en una sola transacción, respeta `excludedTables` (por omisión excluye `taxes`) y conserva `_sqlx_migrations`; no reemplaza ni recrea el archivo SQLite. Hay prueba aislada que valida tablas excluidas y metadatos SQLx.
- `get_version` entrega la versión del paquete Tauri y `open_external_link` permite esquemas `http`, `https` y `mailto` mediante el manejador del sistema operativo.
- `getPrinters`, `printTestTicket`, `printSaleTicket` y `printCloseCashRegisterTicket` usan el plugin ESC/POS; cubren encabezado, productos/descuentos, pagos/cliente/QR, logotipo y totales de corte. El layout ya no es HTML Chromium y deberá compararse con el ticket legacy en hardware.
- `printCloseCashRegisterReportTicket` sigue pendiente: el builder legacy produce un documento PDF tamaño carta, no un ticket térmico. También falta migrar la ruta legacy de PDF para solicitudes sin nombre de impresora.
- `exportDatabase` e `importDatabase` no tenían implementación en el backend Electron ni canal en preload/listeners; no hay formato ni política legacy que se pueda portar con seguridad. Requieren decisión funcional independiente.
