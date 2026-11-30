# Bitácora de migración a Tauri

## 2026-10-23 — Inicio / Fase 0

- Rama actual: `refactor-migrate-tauri` (ya existe; se conserva en lugar de cambiar de rama o crear una rama paralela).
- El árbol de Git ya tenía `.github/migration-tauri-instructions.md` sin seguimiento al iniciar. Se leyó y se dejó intacto.
- Leídas las instrucciones generales y las referencias de arquitectura frontend/backend antes de inventariar.
- Inventario de `packages/preload.cjs`, los listeners cargados desde preload, wrappers públicos de `src/api/electron/`, uso frontend, aplicaciones, persistencia, nativos, recursos y configuración de build completado en `.github/tauri-contract.md`.
- Hallazgos que requieren seguimiento: acceso directo a eventos de sistema en `MainLayout.vue`; cuatro wrappers sin método/canal Electron (`updateConfiguration`, `createConfiguration`, `exportDatabase`, `importDatabase`); `initial_sync` sin exposición; base SQLite actual en `~/.db/mitienda.sqlite`; no hay carpeta de migraciones Knex en el checkout.
- Decisión: aún no migrar módulos, base de datos, impresión ni `sharp`. Mantener Electron intacto durante PoC y migración incremental.
- Estado: Fase 0 completada; PoC Tauri v2 iniciado (Fase 1).

## 2026-10-23 — Fase 1 / PoC Tauri v2

- Añadido `src-tauri/` con el shell Rust mínimo, configuración Tauri v2 y ventana de 1200×800; `frontendDist` apunta a `../dist` y los comandos usan la configuración Vite existente.
- Generados iconos de aplicación desde el asset existente `public/icon.png` con `tauri icon`.
- Añadido `@tauri-apps/cli@^2.12.4` y scripts `tauri`, `tauri:dev` y `tauri:build`. Los scripts Electron no se eliminaron ni modificaron.
- La capability `main-capability` no concede permisos nativos. No se registraron plugins ni comandos/backend.
- Se ignoró `src-tauri/target/` en Git.
- Validación: `npm run tauri -- --version` reporta `tauri-cli 2.12.4`; JSON de configuración válido y validado contra el schema incluido en el CLI.
- `npm run build` no pasa el chequeo TypeScript por errores existentes fuera de este cambio: imports faltantes en `src/api/network/domain/interfaces/{IHttp,IPayload,Response}.ts`, error de tipo en `src/views/auth/views/InitialConfigView.vue:321` y llamada a `warning` inexistente en `src/views/setup/components/UserForm.vue:185`. No se modificaron esos archivos.
- Bloqueo inicial de entorno: en el primer intento no se encontraron `cargo`, `rustc` ni `pkg-config`, por lo que no se pudo validar entonces `tauri dev`/`tauri build`. El usuario instaló/preparó la toolchain después y confirmó que `tauri:dev` abre la ventana y renderiza el frontend; `tauri info` ahora detecta Rust estable, WebKitGTK y las dependencias Linux.
- `npm install` reportó 40 vulnerabilidades en el árbol total. No se ejecutó `npm audit fix` ni se cambiaron dependencias ajenas a Tauri.
- Estado: scaffold presente; runtime de Fase 1 confirmado por el usuario. `tauri build` sigue pendiente porque `npm run build` se detiene en errores TypeScript preexistentes.

## 2026-10-23 — Fase 2 / Adaptador temporal para desbloquear el frontend

- El usuario confirmó que `tauri:dev` ya abre la ventana y carga Vue; el bloqueo concreto era la ausencia de `window.electron` y el uso de sus métodos al iniciar la SPA.
- Añadidos `src/api/backend.ts` y `src/api/index.ts` para seleccionar `electron` (por defecto) o `tauri` con `VITE_BACKEND`; el barrel Electron inicializa el adaptador antes de que `App.vue` ejecute sus consultas.
- Añadido `src/api/tauri/index.ts`: fachada compatible con los métodos IPC actuales, con stubs explícitos de respuesta no exitosa; `getVersion` y `getConfiguration` permiten el arranque y muestran la ruta Login sin backend. `invokeTauriCommand` queda disponible para sustituir stubs por comandos a medida que se migren.
- `src-tauri/tauri.conf.json` fija `VITE_BACKEND=tauri` para dev/build; se añadió `@tauri-apps/api`.
- Los eventos de suspensión/reanudación se exponen ahora vía wrappers y `MainLayout.vue` ya no accede a `window.electron` directamente. Los stubs Tauri no emiten eventos todavía.
- Validación: `npx vite build --mode dev` compiló correctamente; el chequeo `vue-tsc` sigue fallando solo por los siete errores preexistentes descritos en Fase 1. El usuario debe reiniciar `tauri:dev` para que Vite herede el nuevo flag.
- `npm run tauri -- info` detecta `tauri 2.12.5`, `@tauri-apps/api`/CLI `2.12.4`, Rust estable y WebKitGTK 4.1.
- Estado: adaptador stub conectado; **ningún módulo backend está migrado aún**. No se debe interpretar la UI como paridad funcional Tauri.

## 2026-10-23 — Fase 3 / Infraestructura SQLite en Rust

- Añadido SQLx 0.8 con SQLite y migraciones embebidas, limitando features a Tokio/SQLite (sin activar drivers de otras bases de datos).
- `src-tauri/src/database.rs` abre el mismo archivo legacy `~/.db/mitienda.sqlite`, crea `~/.db` si hace falta, configura el pool y se registra como `SqlitePool` en el estado administrado de Tauri antes de abrir la ventana.
- Nueva migración idempotente `src-tauri/migrations/0001_legacy_schema.sql` para las 24 tablas. Conserva nombres, columnas, defaults, checks de enums, UUID generado por SQLite, índices únicos y referencias originales. Se preservan intencionalmente `iventories` y su referencia a `companies.id`; no se corrigen inconsistencias legacy.
- Se porta el `requiredSeed` de impuestos: 20 impuestos, solo para un archivo DB creado por primera vez. Una DB existente nunca se limpia ni re-seed.
- Para mantener comportamiento Knex/SQLite existente, la conexión SQLx deja la verificación de foreign keys desactivada; no se fuerza WAL ni se cambia el archivo a la ubicación app-data de Tauri.
- Validación: `cargo fmt --check`, `cargo check` y prueba Rust con DB temporal pasaron; la prueba verifica las 24 tablas, 20 impuestos, FK histórica y que reabrir una base existente no sobrescribe datos. Comparación independiente Knex-vs-Tauri pasó para columnas/defaults/FKs/índices; los 20 registros del catálogo se compararon con `taxes_seed.cjs`; script SQLite repitió la migración y confirmó idempotencia. No se leyó ni modificó `~/.db/mitienda.sqlite` del usuario.
- Estado: infraestructura SQLite lista. Próximo vertical recomendado: Productos (lecturas/escrituras Rust, comandos Tauri y sustitución del stub correspondiente en el adaptador).

## 2026-10-23 — Seed de desarrollo para Tauri

- Portados los registros de `init_seed.cjs`, `categories_seed.cjs` y `products_seed.cjs`: configuración inicial, usuario/empresa/sucursal/vendedor, asociación de sucursal, 7 categorías, 2 proveedores, 11 productos y 1 cliente con crédito. Se mantienen IDs, valores y relaciones legacy; los UUID que antes eran aleatorios los genera el default SQLite.
- El seed de desarrollo se ejecuta solo en builds debug, únicamente al crear un archivo DB nuevo y solo si `MITIENDA_SEED` contiene `true`, `1`, `yes` u `on`. La opción predeterminada es desactivado. Los impuestos requeridos se insertan después como antes.
- Añadidos `npm run tauri:dev:seed` y `npm run tauri:dev:no-seed` para activar y desactivar explícitamente la opción. `MITIENDA_DB_PATH` permite elegir una DB de pruebas aislada; sin esa variable se conserva `~/.db/mitienda.sqlite`.
- El seed de desarrollo ahora es transaccional. No limpia/reemplaza una DB existente ni modifica la inicialización de Electron.
- Validación: `cargo fmt --check` y 2 pruebas Rust pasaron; cubren el caso normal (sin seed de desarrollo), la inserción de los fixtures y la protección de DB existente. Para probar sin tocar la DB normal: `MITIENDA_DB_PATH=/tmp/mitienda-tauri-seed.sqlite npm run tauri:dev:seed`. Desactivar: `npm run tauri:dev:no-seed` (o el comando normal `npm run tauri:dev`); desactivar no elimina los datos de un archivo ya creado.

## 2026-10-23 — Migración vertical de Productos

- Añadido `src-tauri/src/products.rs` con lecturas de catálogo completo, activos y categoría; joins de proveedor/categoría; descuentos relacionados con `schedule` decodificado; y altas, actualizaciones y bajas SQLx. Se conserva el envoltorio legacy `{ success, message, response }`, el chequeo de barcode duplicado, la serialización de impuestos y los tipos de respuesta del CRUD.
- Registrados los seis comandos en `src-tauri/src/lib.rs` y conectados en el proxy Tauri a los métodos Electron que usan los wrappers públicos. El flujo de callback se mantiene; el resto de APIs no cambia y sigue como stub.
- Las lecturas normalizan `taxes` y las banderas como el repository legacy (incluye sus cuatro booleanos `false` derivados de columnas inexistentes); la respuesta de alta conserva el registro SQL crudo y las de update/delete devuelven filas afectadas. El cambio se limita al módulo Productos y a la documentación del contrato.
- Validación: `cargo fmt --check`, `cargo check` debug/release, 3 pruebas Rust y `npx vite build --mode dev` pasaron. La prueba de Productos cubre lecturas/join/discount, persistencia y formato de impuestos, barcode duplicado, update y delete en DB temporal. El build Vite mostró solo la advertencia existente del tamaño del bundle; no se ejecutó `npm run build` porque el chequeo `vue-tsc` ya tiene errores preexistentes documentados en Fase 1.

## 2026-10-23 — Utilidades restantes y estado de impresión

- Añadido el comando Tauri `clear_database` con transacción, lista de exclusión legacy y protección de `_sqlx_migrations`; la prueba usa un SQLite temporal y no toca `~/.db/mitienda.sqlite`.
- Conectados `getVersion`/`get_version` y `openExternalLink`/`open_external_link`. La apertura externa limita los esquemas a `http`, `https` y `mailto`.
- Añadidos `tauri-plugin-thermal-printer` 2.1.4 (Rust y npm) y el permiso capability mínimo `thermal-printer:default`. Se conectaron enumeración, ticket de prueba, ticket de venta y cierre de caja mediante secciones ESC/POS, con impresora elegida y logo disponible. El plugin declara soporte Linux/macOS/Windows, pendiente de validación con impresora real.
- El reporte de corte tamaño carta y la generación PDF que Electron realiza cuando no se indicó impresora siguen pendientes; ambos ahora fallan explícitamente en Tauri. El formato de impresión de ticket cambia de HTML Chromium a ESC/POS, por lo que requiere comparación visual en hardware antes de dar paridad como terminada.
- Registrado `tauri-plugin-power-monitor` 0.1.0. `onSystemSuspend`/`onSystemResume` ahora registran los eventos nativos y devuelven un cleanup síncrono compatible con Electron, aunque la inicialización Tauri sea asíncrona. En Linux la suspensión/reanudación depende de systemd-logind; el plugin no requiere permiso de capability para suscripciones a eventos, y no se habilita el permiso de consulta de batería que no usa la app.
- `exportDatabase`/`importDatabase` tampoco tenían implementación Electron; quedan fuera hasta definir contrato y política de datos.
- Validación tras integrar los plugins: `cargo fmt --check`, `cargo check --manifest-path src-tauri/Cargo.toml`, `cargo test --manifest-path src-tauri/Cargo.toml --lib` (14/14) y `npx vite build --mode dev` pasaron; `git diff --check` pasó. `npx vue-tsc --noEmit` sigue fallando por siete errores preexistentes ajenos al adaptador (cinco imports `@/app/network/...` no resueltos, `InitialConfigView.vue:321` y `UserForm.vue:185`); no reportó errores en `src/api/tauri/power.ts`. No se inició ni abrió la aplicación, ni se validaron eventos con suspensión real.
