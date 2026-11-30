# Plan de migración: Electron -> Tauri

> Documento creado para guiar a un agente de IA (o desarrollador) paso a paso en la migración de Mitienda POS de Electron a Tauri v2.
> 
> **Objetivo:** Migrar sin romper funcionalidad, manteniendo Vue 3 + Vite en el renderer. Priorizar paridad funcional, seguridad, rendimiento y tamaño de binario.

## 1. Contexto y alcance

Este proyecto se compone de:
- `src/` - SPA Vue 3 (renderer). Accede al backend vía `window.electron` (ver `src/api/electron/`).
- `packages/` - Backend embebido en Electron (main + preload + módulos IPC + SQLite + lógica de negocio).
- `resources/` - Recursos locales (impresión, assets).
- `vite.config.ts`, `package.json` - Configuración actual de build/dev para Electron.

**Restricciones importantes:**
- Mantener el contrato funcional hacia el frontend: **NO** modificar vistas/composables/stores arbitrariamente. Cambiar **ÚNICAMENTE** la capa puente (`src/api/`).
- Preservar la estructura de features bajo `src/views/[feature]/`.
- No romper el esquema de base de datos. Las migraciones deben conservarse o traducirse correctamente.
- Documentar todo cambio arquitectónico en este mismo archivo si hay desviaciones.

## 2. Diagnóstico actual (basado en análisis)

| Componente | Riesgo | Acción |
|---|---|---|
| `packages/main.cjs`, `packages/preload.cjs` | Alto (acoplado a Electron) | Reemplazar por `src-tauri/` (Tauri main/config). Mantener lógica movible. |
| `packages/app/modules/*/*Application.cjs` (ipcMain) | Alto | Convertir a **Tauri Commands** `#[tauri::command]` en Rust. |
| `packages/app/modules/*/*Listeners.cjs` (preload bridge) | Alto (contrato) | Inventariar **TODOS** los métodos. Crear adaptador `src/api/tauri/` equivalente. |
| `packages/app/modules/*/*Repository.cjs` + `knex` | Alto | Reescribir con `sqlx`, `rusqlite`, `tauri-plugin-sql` o equivalente. Portar queries/migraciones. |
| `sqlite3` | Medio-Alto | Usar `tauri-plugin-sql` con SQLite o gestionar con crate nativo. |
| `sharp` | Alto | Sustituir por crate [`image`](https://crates.io/crates/image) en Rust. |
| `packages/app/utils/printer/` | Medio-Alte | Investigar impresión vía Rust/tauri-plugin. Validar con impresora de caja real. |
| `packages/app/network/Http.cjs` | Bajo | Mover a `reqwest` en Rust o dejar accesible desde frontend si aplica. |
| `resources/`, `extraResources` | Medio | Revisar rutas con `tauri::path::BaseDirectory`/`app_handle.path()` |
| Vite + Vue 3 + Pinia + Router + Tailwind + DaisyUI | Bajo | **Sin cambios estructurales**. Solo cambiar bridge. |
 
## 3. Objetivos de migración

- [ ] **Contrato unificado:** Crear un adaptador de backend con interfaz idéntica a `src/api/electron/`. Poder conmutar con flag.
- [ ] **Paridad funcional:** Lograr paridad con módulo por módulo (Productos, Ventas, Caja, Clientes, Configuración, Impresión, etc.).
- [tag] **Rendimiento:** Reducir RAM/CPU y tamaño de instalador vs Electron.
- [ ] **Seguridad:** Aplicar principio de mínimo privilegio (capabilities/permissions de Tauri).
- [ ] **Instaladores:** Generar `.msi/.exe`, `.AppImage/.deb` o `.dmg` con `tauri build`.
- [ ] **Base de datos preservada:** Mantener compatibilidad con DB existente o migración controlada.

## 4. Plan por fases

### Fase 0: Inventario y preparación (OBLIGATORIO)
**Tiempo estimado:** 1-2 días. **Riesgo:** Bajo.

| Tarea | Acción | Verificación |
|---|---|---|
| **0.1** | Crear rama: `git checkout -b tauri-migration` (o `tauri-poc`). | Rama creada. |
| **0.2** | Inventariar puente IPC. Leer `packages/preload.cjs` completo. | Listado de `window.electron` completo. |
| **0.3** | Inventariar todos los `*Listeners.cjs`. | Mapa `módulo -> métodos expuestos`. |
| **0.4** | Grepear usos en frontend. Buscar `window.electron.` y `useElectron`/wrappers en `src/`. | Documento con **todos** los llamados únicos. |
| **0.5** | Inventariar módulos backend: `packages/app/modules/*`, `utils/`, `helpers/`, `network/`, `database/`. | Árbol de dependencias claro. |
| **0.6** | Inventariar nativos: revisar `sharp`, `sqlite3`. Buscar usos. | Lista de funciones a sustituir. |
| **0.7** | Crear archivo de contrato: `.github/tauri-contract.md` con interfaz TypeScript unificada para el backend. | Contrato aprobado/validado. |

**Entregable:** `tauri-contract.md` + inventario completo.

### Fase 1: PoC Tauri v2 (Sin backend aún)
**Tiempo estimado:** 0.5-1 día. **Riesgo:** Bajo.

| Tarea | Acción | Verificación |
|---|---|---|
| **1.1** | Inicializar Tauri v2 en repo. Seguir https://v2.tauri.app/start/create-project/ (integrar con Vite existente). | Carpeta `src-tauri/` creada. |
| **1.2** | Configurar `tauri.conf.json`. Apuntar `frontendDist` a `../dist`. Ajustar `build.beforeDevCommand`/`beforeBuildCommand` para usar `vite`. | `npm run tauri dev` arranca con ventana vacía. |
| **1.3** | Ajustar scripts `package.json`. Añadir `tauri:dev`, `tauri:build`. **NO** eliminar scripts Electron aún. | Scripts funcionales. |
| **1.4** | Build de prueba: `npm run build` + `npm run tauri build` (solo para validar toolchain Rust). | Binario/instalador generado sin errores. |
| **1.5** | Verificar Vue renderiza correctamente desde Tauri. | UI idéntica, sin llamadas al backend. |

**Entregable:** PoC funcional corriendo con WebView de Tauri.

### Fase 2: Capa puente adaptadora (Feature flag)
**Tiempo estimado:** 1-2 días. **Riesgo:** Medio.

| Tarea | Acción | Verificación |
|---|---|---|
| **2.1** | Crear `src/api/tauri/` con estructura espejo a `src/api/electron/`. Incluir `index.ts` con interfaz común. | Estructura creada. |
| **2.2** | Crear interfaz común `src/api/backend.ts` (o `types/backend.ts`). Debe coincidir con lo inventariado en Fase 0.7. | Tipo compartido entre adaptadores. |
| **2.3** | Implementar adaptador Tauri: usar `invoke()` de `@tauri-apps/api/core` para comandos. Crear stubs por método hasta migrar. | Métodos con firma idéntica. |
| **2.4** | Añadir feature flag: `VITE_BACKEND=electron|tauri`. Crear factory `src/api/index.ts` que seleccione adaptador según flag. | Cambio de flag conmuta sin tocar vistas. |
| **2.5** | Reemplazar importación global: asegurarse que **TODOS** los accesos usen `src/api/*` (ya existe, verificar). Ajustar solo si hay usos directos de `window.electron`. | `grep -rn "window.electron" src/` devuelve **solo** wrappers o 0 fuera de `src/api/electron/`. |

**Entregable:** Conmutador funcional. Electron sigue 100% operativo.

### Fase 3: Infraestructura Rust (DB, paths, utilidades)
**Tiempo estimado:** 2-4 días. **Riesgo:** Alto.

| Tarea | Acción | Verificación |
|---|---|---|
| **3.1** | Configurar `src-tauri/Cargo.toml`. Añadir dependencias: `tauri`, `serde`, `serde_json`, `tokio` (async), `sqlx` o `tauri-plugin-sql`, `rusqlite`, `image`, `reqwest`, `thiserror`, `chrono`, etc. | Compila con `cargo build`. |
| **3.2** | Configurar plugins Tauri v2: `tauri-plugin-shell`, `tauri-plugin-fs`, `tauri-plugin-dialog`, `tauri-plugin-sql` (si se usa). Añadir capabilities/permissions mínimos. | Plugins registrados. |
| **3.3** | Gestionar rutas de DB: usar `app_handle.path().app_data_dir()` o `app_config_dir()` para colocar `database.sqlite` (mantener ubicación lógica o migrar). | DB accesible desde Rust. |
| **3.4** | Implementar conexión SQLite. Si se usa `tauri-plugin-sql`, definir `sqlite:mitienda.db` con migraciones. | Conexión exitosa. |
| **3.5** | Portar migraciones `packages/app/database/migrations/` a formato compatible (`sqlx migrate` o `tauri-plugin-sql migrations`). **Guardar estructura original**. | Migraciones aplicadas al arrancar. |
| **3.6** | Implement helpers Rust: logging, respuesta JSON estándar (igual estructura que Electron backend devuelve), errores. | Helpers reutilizables. |

**Entregable:** Infraestructura base lista para comandos.

### Fase 4: Migración módulo por módulo (Vertical)
**Principio:** **Un módulo a la vez, con paridad total antes de pasar al siguiente.**
**Tiempo estimado:** 2-6 semanas (depende del módulo). **Riesgo:** Alto.

Elegir orden: **Productos** -> **Ventas** -> **Clientes** -> **Caja** -> **Configuración** -> otros.

| Tarea | Acción | Verificación |
|---|---|---|
| **4.1** | Seleccionar módulo `M` de `packages/app/modules/M/`. Leer `*Application.cjs`, `*Repository.cjs`, `*Service.cjs`, `*Listeners.cjs`. | Entender flujo completo. |
| **4.2** | Crear estructura Rust: `src-tauri/src/modules/m/` con `mod.rs`, `commands.rs`, `repository.rs`, `service.rs`, `models.rs`. | Estructura limpia. |
| **4.3** | Portar **Repository**: traducir consultas Knex a SQL crudo (params) o query builder Rust. Validar tipos. | Consultas equivalentes. |
| **4.4** | Portar **Service** (si existe): `Http.cjs` -> `reqwest`. APIs remotas funcionando. | Llamadas remotas OK. |
| **4.5** | Crear **Tauri Commands** en `commands.rs`: replicar handlers de `*Application.cjs` exactamente (nombres, params, retorno). Registrar en `lib.rs`/`main.rs`. | Comandos registrados. |
| **4.6** | Conectar adaptador `src/api/tauri/modules/M/`: reemplazar stub por `invoke('module_method', {...})`. | Frontend llama a Tauri. |
| **4.7** | Pruebas manuales exhaustivas: listar, crear, editar, eliminar, validaciones, errores. Comparar con Electron. | **Paridad 100%**. Sin regresiones. |
| **4.8** | Commit atómico por módulo: `feat(tauri): migrate module [nombre]` | Commit limpio. |

**Recomendado:** No migrar `sharp`/impresión hasta tener 2-3 módulos funcionales y entender el flujo completo.

### Fase 5: Sustitución de nativos (sharp, impresión, archivos)
**Tiempo estimado:** 2-4 días. **Riesgo:** Alto.

| Tarea | Acción | Verificación |
|---|---|---|
| **5.1** | **sharp**: Buscar todos usos en backend/frontend. Mapear transformaciones (resize, format, quality). | Inventario completo. |
| **5.2** | Implementar en Rust con crate `image`. Crear comando `process_image` o similar. | Funcional con formatos usados. |
| **5.3** | Sustituir llamadas: adaptar módulo que use `sharp` a invocar comando Tauri. | Imágenes procesadas correctamente. |
| **5.4** | **Impresión**: Revisar `packages/app/utils/printer/`. Investigar opciones: `tauri-plugin-printer` (comunidad) o impresión via `windows` API / `escpos` crates / `lp` nativo. Probar con impresora **real**. | Ticket impreso idéntico. |
| **5.5** | **Archivos**: Migrar acceso a `resources/` usando `tauri_plugin_fs` con permisos mínimos. Validar lectura/escritura. | Archivos accesibles. |
| **5.6** | Validar rutas `extraResources` vs `app_data_dir`. Ajustar código Rust/Frontend. | Sin errores de ruta. |

**Entregable:** Nativos portados sin Node.

### Fase 6: Limpieza, pruebas, build y decisión
**Tiempo estimado:** 1-2 días. **Riesgo:** Medio.

| Tarea | Acción | Verificación |
|---|---|---|
| **6.1** | Migrar **TODOS** los módulos restantes (Fase 4). | Sin stubs pendientes en adaptador Tauri. |
| **6.2** | Eliminar flag o dejarlo: pasar a **Tauri como único backend**. Eliminar `src/api/electron/` solo si ya no se usa. **NO** eliminar código Electron sin confirmar. |
| **6.3** | Eliminar dependencias obsoletas: `electron`, `electron-builder`, `concurrently`, `wait-on`, `electron-devtools-installer` si ya no necesarios. Revisar `package.json`. |
| **6.4** | Limpiar scripts: remover `electron:*`, `app:build`. Añadir scripts Tauri definitivos. | `package.json` limpio. |
| **6.5** | Pruebas integrales: Ventas completas, caja (apertura/cierre), impresión, clientes, productos, configuración, facturación. | Flujo completo funcional. |
| **6.6** | Build producción: `npm run tauri build`. Comparar tamaño instalador Electron vs Tauri, RAM/CPU en uso real. | Métricas favorables o aceptables. |
| **6.7** | Probar instalador en **máquina limpia** (VM/PC sin dev). Validar DB inicial, migraciones, permisos. | Instalador funcional. |

**Entregable:** Migración completa y validada.

## 5. Estructura objetivo

```text
mitienda-pos/
├── src/                      # Vue 3 (sin cambios mayores)
│   ├── api/
│   │   ├── backend.ts        # Interfaz común
│   │   ├── index.ts          # Factory con feature flag
│   │   ├── electron/         # Mantenido durante transición
│   │   └── tauri/            # Nuevo adaptador
│   └── ...
├── src-tauri/                # Nuevo (Tauri v2)
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/         # Permisos mínimos
│   ├── icons/                # Iconos
│   └── src/
│       ├── main.rs
│       ├── lib.rs
│       ├── db/               # Conexión/migraciones
│       ├ modules/           # Módulos portados a Rust
│       │   ├── products/
│       │   ├── sales/
│       │   └── ...
│       ├── utils/            # Helpers
│       └── types/            # DTOs/errores
├── packages/                 # DEPRECIAR tras Fase 6 (mantener mientras transición)
└── .github/
    ├── migration-tauri-instructions.md  # ESTE ARCHIVO
    ├── tauri-contract.md                # Generado en Fase 0.7
    # PRAXIMOS
    
    2:00 p.m.
    # Todo o nada
    ...
}
```

## 6. Reglas para el agente de IA

- **Inventario primero:** Nunca empezar a escribir código Rust/Vue sin haber completado **Fase 0**.
- **Paridad ante todo:** Si hay duda, comparar con comportamiento Electron. No "mejorar" lógica sin motivo.
- **Módulo por módulo:** Trabajar verticalmente. Probar cada módulo antes de siguiente.
- **Contrato sagrado:** La interfaz de `src/api/backend.ts` debe ser **EXACTA** con lo que usa frontend. Los nombres de comandos Tauri deben coincidir con el contrato.
- **Sin atajos:** No sustituir repositorios completos por `SELECT *` simplificado. Portar reglas de negocio tal cual.
- **Rust idiomatic pero pragmático:** Escribir código funcional y claro. Documentar funciones comple 
사항이 많아요. 계속 쓰겠습니다.

여기까지 작업했습니다. 이어서 마저 작성하겠습니다.

```markdown
# Plan de migración: Electron -> Tauri (continuación)

## 6. Reglas para el agente de IA (continuación)

- **Migraciones DB:** No crear esquema nuevo. Traducir migraciones existentes o asegurar compatibilidad con BD ya creada.
- **Nativos con cuidado:** `sharp` y impresión son los puntos con mayor probabilidad de fallo. Validar con casos reales.
- **Feature flag siempre:** Mantener `VITE_BACKEND=electron|tauri` hasta pasar **TODAS** las pruebas integrales (Fase 6.5).
- **Commits semánticos:** Usar prefijos `feat(tauri):`, `refactor(tauri):`, `fix(tauri):`, `chore(tauri):`. Un módulo = un commit (o varios coherentes).
- **Documentar desviaciones:** Si hay que desviarse de Knex/estructura, anotar razón, alternativas y prueba en `.github/migration-tauri-log.md` (crear si no existe).
- **Permisos mínimos:** En `src-tauri/capabilities/`, otorgar solo permisos necesarios (`fs:read`, `fs:write`, `sql:allow-execute`, etc.). No otorgar `core:default` completo sin revisar.
- **Errores consistentes:** Retornar errores con formato coherente. Frontend ya maneja errores; mantener estructura similar.
- **No eliminar Electron:** Hasta **6.6-6.7** completados y validados en máquina limpia. Eliminar solo tras aprobación explícita.

## 7. Checklist diario del agente

Para cada sesión de trabajo, seguir este checklist:

- [ ] **Inicio:** Leer este documento + `.github/tauri-contract.md` + `.github/migration-tauri-log.md` (si existe).
- [ ] **Estado:** Verificar rama actual, flag backend, qué fase/módulo se está trabajando.
- [ ] **Inventario activo:** Si cambia módulo, leer `packages/app/modules/[modulo]/` completo.
- [ ] **Paridad:** Antes de pasar módulo, comparar listas de endpoints/comandos vs contrato.
- [ ] **Pruebas:** Ejecutar manualmente flujos clave del módulo migrado.
- [ ] **Commit:** Commit semántico con mensaje claro.
- [ ] **Cierre:** Actualizar `.github/migration-tauri-log.md` con progreso, bloqueos, decisiones.

## 8. Comandos útiles

```bash
# Fase 0
grep -rn "window.electron" src/ | wc -l
grep -rn "ipcMain" packages/
grep -rn "listeners" packages/app/modules/

# Fase 1
npm run tauri dev
npm run tauri build

# Fase 2
VITE_BACKEND=tauri npm run tauri dev  # con adaptador
VITE_BACKEND=electron npm run dev     # modo Electron

# Desarrollo
cd src-tauri && cargo clippy
cd src-tauri && cargo fmt
```

## 9. Recursos y referencias

- [Tauri v2 Documentation](https://v2.tauri.app/)
- [Tauri Commands](https://v2.tauri.app/develop/calling-rust/)
- [Tauri SQL Plugin](https://v2.tauri.app/plugin/sql/)
- [Tauri FS Plugin](https://v2.tauri.app/plugin/file-system/)
- [sqlx](https://github.com/launchbadge/sqlx)
- [image crate](httpshttps://crates.io/crates/image)
- [reqwest](https://docs.rs/reqwest/latest/reqwest/)
- **Referencias internas:** `.github/references/packages.md`, `.github/references/src.md`, `AGENTS.md`

## 10. Veredicto operativo

**Estrategia:** **Incremental, vertical y reversible**.

- **Riesgo controlado:** Mantener Electron hasta finalizar Fase 6.
- **Éxito medible:** Paridad por módulo, no "migra todo al mismo tiempo".
- **Ganancias reales:** Solo vale la pena si tras migrar 1-2 módulos críticos se logra funcionalidad idéntica.
- **Tiempo real:** Expectativa realista **4-8 semanas** con dedicación completa, dependiendo de experiencia Rust y complejidad de impresión/`sharp`.

**Regla de oro:** *Inventario > Código. Paridad > Optimización. Validación > Suposición.*
```