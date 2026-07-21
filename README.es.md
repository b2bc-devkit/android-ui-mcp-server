# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | **[Español](README.es.md)** | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

Servidor MCP para Android para automatizar dispositivos Android mediante ADB y UIAutomator2.

Proporciona **82 herramientas MCP** en tres categorías:

| Categoría | Prefijo | Cantidad | Descripción |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | Comunicación con el dispositivo mediante ADB (shell, install, screenshot, logcat, port forwarding, WiFi, etc.) |
| UI | `ui_*` | 32 | Automatización de UI mediante UIAutomator2 (click, swipe, getTree, OCR, image matching, clipboard, etc.) |
| Playwright | `pw_*` | 28 | Automatización de WebView mediante Chrome DevTools Protocol (click, eval, React tree, scroll, etc.) |

## Arquitectura

**100% backend en Rust.** Cada herramienta es un struct que implementa el trait `McpTool` (ver `crates/mcp-server/src/tools/mcp_tool.rs`), siguiendo la convención: **un struct = un archivo**, nombre del archivo = nombre de la herramienta (snake_case), p. ej. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # Trait común
├── registry.rs           # Registro central de todas las herramientas
├── adb/                  # 22 herramientas ADB
├── ui/                   # 32 herramientas UI
└── pw/                   # 28 herramientas Playwright/WebView
```

El binario del servidor (`android-mcp-server`) inicia tanto el transporte stdio de MCP (para agentes de IA) como un servidor HTTP de UI de administración (axum + Socket.io) de forma concurrente.

### UI de administración e i18n

La interfaz web (panel de administración) se encuentra en `ui/src/`. Es un frontend de React 19 servido por el servidor HTTP de Rust.

```
ui/src/
├── App.tsx               # Componente raíz — conecta hooks y componentes
├── types.ts              # Tipos compartidos (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacionalización (12 idiomas)
│   ├── index.ts          #   Agregador de bundles, t(), detectLocale()
│   ├── types.ts          #   Tipos Locale, LocaleOption
│   └── ui/               #   Cadenas de UI (~160 claves × 12 idiomas, en = fuente de verdad)
├── hooks/                # Hooks de React (cada estado/lógica en un archivo separado)
├── components/           # Componentes de UI (un archivo = un componente)
└── utils/                # Funciones auxiliares puras (sin dependencia de React)
```

### App de escritorio Tauri

El panel de administración se ejecuta en una aplicación de escritorio **Tauri** (reemplaza la antigua app de Electron). La app de Tauri inicia el servidor HTTP en una tarea en segundo plano y abre una ventana WebView. Los clientes de IA lanzan el binario `android-mcp-server` directamente para el transporte stdio.

## Build

Todas las puertas de build y calidad están conectadas a través de [Wireit](https://github.com/google/wireit) (el orquestador de build incremental de Google) con caché por hash de contenido — volver a ejecutar `npm run build` omite cualquier paso cuyas entradas no hayan cambiado.

```
npm run verify             # VERIFICACIÓN completa (caché de Wireit):
                            #   puertas de calidad (build) + builds de release (rust, tauri, installer)
npm run build              # solo puertas de calidad:
                            #   vite build (UI) + biome:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # solo construye el bundle de la UI de administración (vite)
npm run build:rust         # cargo build --release -p mcp-server (backend en Rust)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (app Tauri)
npm run build:installer    # cargo build --release --manifest-path installer/src-tauri (installer)
npm run dev                # ejecuta el servidor en modo dev (cargo run -p mcp-server)
npm start                  # igual que dev (cargo run -p mcp-server)
```

### Gates de calidad, perfilado y análisis de Rust

```
npm run setup:rust-tools   # bootstrap multiplataforma — instala todas las herramientas siguientes
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, toolchains nightly para dylint/miri)

# Gates bloqueantes (ejecutados por `npm run build` vía Wireit):
npm run cargo:fmt          # cargo fmt --check (formato)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (advisories, bans, licenses, sources)
npm run cargo:machete      # cargo machete (dependencias no usadas)

# Gates solo para nightly (workflow de CI rust-analysis.yml separado):
npm run cargo:dylint       # lints personalizados de la empresa (nightly-2026-04-16)
npm run cargo:miri         # detección de seguridad de memoria / UB (nightly)
npm run cargo:nightly      # ambos: cargo:dylint + cargo:miri (caché de Wireit)

# Benchmarks (bajo demanda):
npm run bench              # benchmarks de CPU con criterion
npm run bench:callgrind    # benchmarks de conteo de instrucciones con iai-callgrind

# Perfilado (bajo demanda):
npm run profile:flamegraph # flamegraph de CPU
npm run profile:samply     # muestreador de CPU (profiler)
npm run profile:dhat       # perfilado de heap (feature dhat-heap)
```

## Tests

```
cargo test -p mcp-server    # pruebas unitarias de Rust
cargo test -p mcp-common    # pruebas del crate compartido
npm run test:e2e            # build:rust (Wireit) + pruebas e2e de Playwright
```

Ver [AGENTS.md](AGENTS.md) para más detalles.

## Seguridad (análisis CVE con Trivy)

El proyecto usa [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) para ejecutar el escáner de vulnerabilidades [Trivy](https://aquasecurity.github.io/trivy/) de Aqua Security. `trivy-scan` descarga el binario oficial de Trivy para tu SO/CPU en el primer uso, verifica su checksum SHA-256 y lo almacena en caché en tu directorio de caché de usuario. No se requiere instalación manual.

```
npm run trivy:scan  # análisis HIGH/CRITICAL (salida en tabla); configurado via trivy.yaml
```

En CI (`.github/workflows/ci.yml`), el job `test` ejecuta la build completa de Wireit incluyendo `trivy:scan` como puerta bloqueante, más `cargo fmt --check`, `cargo clippy`, `cargo deny check`, `cargo machete` y `cargo test`. Un job `security-reports` separado genera informes JSON + HTML como artefactos.

## Bibliotecas y herramientas

El proyecto está construido sobre una cadena de herramientas moderna y consciente de la CPU. Bibliotecas y herramientas clave:

| Herramienta | Versión | Rol |
|-------------|---------|-----|
| [Rust](https://www.rust-lang.org/) | stable | Servidor backend (82 herramientas MCP, HTTP, stdio, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Solo UI frontend (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler de la UI de administración |
| [Biome](https://biomejs.dev/) | 2.x | Lint + formato (reemplaza ESLint/Prettier, reglas `all` + nursery) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Orquestador de build con caché (conecta todos los pasos de `npm run build` / `verify`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Escaneo de CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Shell de escritorio para el panel de administración (reemplaza Electron) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | Auditoría de dependencias / licencias / seguridad (gate de Wireit) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | Detección de dependencias no usadas (gate de Wireit) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | Lints personalizados de la empresa (`tools/dylint/company_lints`, nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | Detección de seguridad de memoria / UB para código `unsafe` (nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | Benchmarks de CPU + detección de regresiones |
| [iai-callgrind](https://github.com/iai-callgrind/iai-callgrind) | 0.16.x | Benchmarks de conteo de instrucciones (deterministas, sin ruido) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | Perfilado de CPU (visualización flamegraph) |
| [samply](https://github.com/mstange/samply) | 0.13.x | Muestreador de CPU (profiler) |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | Perfilado de heap + análisis de sitios de asignación |

Todos los pasos del build (`vite`, `biome:check`, `trivy:scan`, `cargo:fmt`, `cargo:clippy`, `cargo:deny`, `cargo:machete`) y las builds de release (`build:rust`, `build:tauri`, `build:installer`) están conectados a través de Wireit y se ejecutan como un único `npm run build` / `npm run verify` con caché por hash de contenido. El análisis solo para nightly (dylint, miri) se ejecuta en un workflow de CI `rust-analysis.yml` separado.

## Configuración de WiFi en el inicio

- El asistente interactivo de configuración WiFi está disponible en el panel de administración (app Tauri o navegador en `http://127.0.0.1:<port>`).
- El emparejamiento y la conexión se realizan a través del asistente en la UI — no se requieren variables de entorno.

Ver [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) para más detalles.

## Selección de dispositivo (`serial`)

Las herramientas que ejecutan comandos en un dispositivo soportan un campo opcional `serial`.

### Comportamiento

- si proporcionas `serial` → el comando se dirige al dispositivo especificado,
- si omites `serial` y hay exactamente 1 `device` → el servidor lo selecciona automáticamente,
- si omites `serial` y hay más de 1 `device` → el servidor devuelve un error claro con una lista de seriales y un ejemplo.

Ejemplo de error:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

Ejecuta un comando en el contexto UID de la aplicación mediante `run-as`.

### Parámetros

- `packageName` (obligatorio) — p. ej. `com.mparted`
- `command` (obligatorio) — comando de shell ejecutado bajo `run-as`
- `serial` (opcional) — dispositivo de destino

### Ejemplo de uso

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
}
```

### Requisitos de `run-as`

- la aplicación debe estar instalada,
- la aplicación debe soportar `run-as` (debuggable),
- el comando se ejecuta mediante `sh -c` (soporta redirecciones, `;`, `|`, etc.).

## Herramientas de WebView y Playwright/React (`pw_*`)

Las herramientas de Playwright/React para WebView operan sobre una conexión CDP activa.

### Gestión de conexión

- si no hay conexión activa y se detecta exactamente **1** WebView → la conexión se establece automáticamente,
- si se detecta **más de 1** WebView → debes especificar `packageName` (funciona en todas las herramientas `pw_*`, p. ej. `pw_getReactTree`, `pw_click`) o usar manualmente `ui_webview` con el comando `connect`,
- si no se detecta ningún WebView → asegúrate de que la pantalla del WebView esté visible y `webContentsDebuggingEnabled=true`.

### Invocaciones paralelas de `pw_*`

- Las solicitudes `pw_*` se serializan por sesión de controlador para evitar carreras RPC en llamadas paralelas (p. ej. `pw_eval` + `pw_getReactTree`).

### Escenario de smoke test (WebView + `pw_*`)

La siguiente secuencia te permite verificar rápidamente que el canal CDP y las herramientas `pw_*` funcionan correctamente.

1) Listar los WebViews disponibles

```json
{
	"command": "list"
}
```

2) (Opcional) conexión explícita cuando hay múltiples WebViews

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) Prueba simple de JS en el WebView

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) Prueba del árbol de React

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Nota: `pw_getReactTree` ahora tiene un preflight rápido. Cuando el WebView actual no tiene un hook de React (`__REACT_DEVTOOLS_GLOBAL_HOOK__`), la herramienta devuelve inmediatamente una estructura vacía y un `warning` en lugar de esperar el timeout completo de RPC.

Resultado esperado:
- ningún error `Not connected to any WebView`,
- una respuesta correcta para `pw_eval`,
- un árbol devuelto (o un mensaje controlado si la pantalla no es una aplicación React).

En un `connect` fallido, la respuesta ahora incluye:
- `error` con el motivo específico (`Reason: ...`),
- `details` (incluyendo `packageName`, `socketName`, una pista de diagnóstico).

## Documentación de herramientas

La documentación detallada de cada herramienta (parámetros, ejemplos) se encuentra en el directorio `docs/tools/`:

- `docs/tools/ar/` — documentación en árabe
- `docs/tools/de/` — documentación en alemán

## CI

`.github/workflows/ci.yml` se ejecuta en push/PR a `main`, tanto en `ubuntu-latest` como en `windows-latest`:
- `npm ci && npm run build && npm run test:coverage`
- Un job `security-scan` separado ejecuta el análisis CVE de Trivy (HIGH/CRITICAL, `--ignore-unfixed`)
