# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | **[Español](README.es.md)** | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

Servidor MCP para Android para automatizar dispositivos Android mediante ADB y UIAutomator2.

Proporciona **83 herramientas MCP** en cuatro categorías:

| Categoría | Prefijo | Cantidad | Descripción |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | Comunicación con el dispositivo mediante ADB (shell, install, screenshot, logcat, port forwarding, WiFi, etc.) |
| UI | `ui_*` | 32 | Automatización de UI mediante UIAutomator2 (click, swipe, getTree, OCR, image matching, clipboard, etc.) |
| Playwright | `pw_*` | 28 | Automatización de WebView mediante Chrome DevTools Protocol (click, eval, React tree, scroll, etc.) |
| Diagnostics | `diag_*` | 1 | Autodiagnóstico del servidor MCP (lectura de los registros internos del servidor — el mismo flujo del panel Diagnóstico) |

## Arquitectura

**100% backend en Rust.** Cada herramienta es un struct que implementa el trait `McpTool` (ver `crates/mcp-server/src/tools/registry.rs`), siguiendo la convención: **un struct = un archivo**, nombre del archivo = nombre de la herramienta (snake_case), p. ej. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── registry.rs           # Registro central de todas las herramientas
├── adb/                  # 22 herramientas ADB
├── ui/                   # 32 herramientas UI
└── pw/                   # 28 herramientas Playwright/WebView
```

La aplicación es una **aplicación de escritorio nativa Tauri v2** — un único proceso que posee todo el estado del backend (listener MCP, ADB, caché del emulador, scrcpy, diagnósticos, registro de herramientas). Los clientes de IA inician un pequeño binario `android-mcp-proxy` que conecta stdio ↔ TCP localhost autenticado con el host Tauri. El frontend de React se comunica con el backend exclusivamente mediante la IPC nativa de Tauri (`invoke` + `Channel<UiEvent>`) — sin servidor HTTP, sin Socket.IO, sin WebSocket del navegador.

### UI de administración e i18n

La interfaz web (panel de administración) se encuentra en `ui/src/`. Es un frontend de React 19 cargado por el WebView de Tauri que se comunica con el backend de Rust mediante IPC nativo.

```
ui/src/
├── App.tsx               # Componente raíz — conecta hooks y componentes
├── nativeClient.ts       # Single import point for @tauri-apps/api (invoke + Channel)
├── types.ts              # Tipos compartidos (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacionalización (12 idiomas)
│   ├── index.ts          #   Agregador de bundles, t(), detectLocale()
│   ├── types.ts          #   Tipos Locale, LocaleOption
│   └── ui/               #   Cadenas de UI (~430 claves × 12 idiomas, en = fuente de verdad)
├── hooks/                # Hooks de React (cada estado/lógica en un archivo separado)
│   └── useUiEvents.ts      #   Subscribes to Channel<UiEvent> + gap detection → resync
├── components/           # Componentes de UI (un archivo = un componente)
│   └── LivePreviewSection.tsx # Native Channel<Vec<u8>> live preview (no WebSocket)
└── utils/                # Funciones auxiliares puras (sin dependencia de React)
```

### App de escritorio Tauri

El panel de administración se ejecuta en una aplicación de escritorio **Tauri v2**. La aplicación Tauri ES el backend — inicia el listener TCP de MCP, posee todo el estado compartido (`AppRuntime`) y sirve el frontend de React mediante el WebView nativo de Tauri. Los clientes de IA inician `android-mcp-proxy` (un pequeño puente stdio ↔ TCP) que se conecta al listener MCP de la aplicación Tauri mediante TCP localhost autenticado. Ver [ARCHITECTURE.md](ARCHITECTURE.md) para detalles.

## Instalación

### macOS (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # opcional: arranque automático al iniciar sesión
```

La fórmula instala la app de la bandeja `android-ui-mcp-server` y el puente
MCP `android-mcp-proxy` como simples binarios universales: no existe un
bundle `.app`. La distribución evita deliberadamente los casks: Homebrew
propaga los atributos de cuarentena de macOS a los ejecutables instalados
mediante casks, lo que hacía que los binarios sin firma se bloquearan al
iniciarse directamente (incluido `android-mcp-proxy` iniciado por clientes
de IA). Los binarios instalados mediante la fórmula no quedan en cuarentena.
¿Estás migrando desde el cask descontinuado? Ejecuta primero
`brew uninstall --cask android-ui-mcp-server` y, después, instala la
fórmula como se indica arriba.

**Permiso de red local.** La depuración inalámbrica necesita acceso a la LAN, y macOS atribuye cada conexión — incluidas las del servidor ADB que la aplicación genera — a la identidad de la aplicación. El binario lleva su identidad de bundle incrustada en el ejecutable, así que la primera vez que toca la red macOS puede mostrar el aviso «quiere acceder a dispositivos de tu red local». Apruébalo una vez; el permiso se asocia al identificador de bundle y sobrevive a las actualizaciones del gestor de paquetes. Si el aviso fue descartado o denegado, el emparejamiento y la conexión fallan silenciosamente con «No route to host» — vuelve a activar la aplicación en Ajustes del Sistema → Privacidad y seguridad → Red local.

### Windows (Scoop)

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

El paquete instala `android-ui-mcp-server.exe` junto a
`android-mcp-proxy.exe` y crea un acceso directo en el menú Inicio para la
app de la bandeja. Requiere WebView2 Runtime, que está preinstalado en Windows 11
y en la mayoría de los sistemas Windows 10 actualizados.
La primera conexión de un cliente MCP inicia automáticamente la aplicación de la bandeja si aún no se está ejecutando; el acceso directo del menú Inicio solo es necesario para abrir el panel manualmente.
El paquete está indexado en [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false).

### Linux (Homebrew)

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # opcional: arranque automático al iniciar sesión
```

La misma fórmula de Homebrew sirve para macOS y Linux. Los binarios enlazan
las bibliotecas GTK/WebKit del sistema, así que instálalas primero con el
gestor de paquetes de tu distribución — Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`, Fedora:
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`. En Linux,
`brew services` registra una unidad de usuario de systemd.

## Actualizaciones y desinstalación

La app se mantiene actualizada mediante el gestor de paquetes que la
instaló. La barra superior muestra la versión instalada como un pequeño
chip; al pasar el cursor sobre él se muestran los detalles de la
actualización. Cuando se publica una nueva versión, la app la descarga y la
prepara en segundo plano, y el chip se convierte en el botón
**Reiniciar para actualizar**.

- **macOS/Linux:** la comprobación actualiza el tap de Homebrew y ejecuta
  `brew upgrade` mientras la app sigue en ejecución, por lo que la nueva
  versión se activa al instante al reiniciar.
- **Windows:** Scoop se niega a actualizar una aplicación cuyos procesos
  siguen activos, por lo que un proceso auxiliar independiente aplica la
  actualización mientras la app se reinicia: el primer inicio después de
  una actualización puede tardar un poco más.

El mismo popover también ofrece **Desinstalar** tras una confirmación. La
app se cierra y un proceso auxiliar independiente la elimina por completo:
en macOS/Linux, primero detiene el servicio de Homebrew para que el gestor de servicios (launchd/systemd) no pueda
relanzar la app mientras se cierra y, después, desinstala la fórmula; en
Windows, espera a que la app se cierre, finaliza los procesos
`android-mcp-proxy` residuales y ejecuta `scoop uninstall`. En ambos casos
también se elimina el directorio de datos de la aplicación. Las entradas de
configuración que otras aplicaciones (clientes MCP) crearon para
`android-mcp-proxy` se dejan intactas, porque pertenecen a esas
aplicaciones.

## Servidor UiAutomator2 persistente

Para cada dispositivo conectado, el backend mantiene vivo un [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server) (v10.6.6) persistente bajo instrumentación. Las herramientas `ui_*` (árbol de UI, acciones tap/swipe, capturas de pantalla) son atendidas por él cuando está en ejecución y, en caso contrario, recurren de forma transparente a los comandos `adb shell` habituales.

- Los dos APK del servidor se descargan una sola vez desde GitHub Releases a `~/.android-mcp-server/`, se verifican con resúmenes SHA-256 fijados (igual que el JAR del servidor scrcpy) y se instalan solo si faltan o están desactualizados.
- El estado por dispositivo (`stopped / installing / starting / running / error / disabled`), la versión del servidor y el puerto local de reenvío se muestran en la UI de administración: en los widgets del encabezado **Dispositivos conectados** (junto a los widgets de ADB y scrcpy) y en los detalles de cada sesión.
- La función puede activarse o desactivarse en tiempo de ejecución (interruptor global / reinicio por dispositivo en el popover del widget) o deshabilitarse al inicio mediante `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1`.

## Vista previa en vivo (scrcpy)

La UI de administración puede reflejar la pantalla de un dispositivo con el protocolo scrcpy v3.1: el JAR del servidor se envía por sesión y transmite H.264 (hasta 768 px / 30 fps / 4 Mbps) a través de un túnel ADB reverse, decodificado en el frontend con WebCodecs (`@yume-chan/scrcpy-decoder-webcodecs`). La entrada táctil se inyecta de vuelta por el socket de control de scrcpy. El estado de transmisión por dispositivo se muestra en el widget scrcpy del encabezado **Dispositivos conectados**.

## Build

Todas las puertas de build y calidad están conectadas a través de [Wireit](https://github.com/google/wireit) (el orquestador de build incremental de Google) con caché por hash de contenido — volver a ejecutar `npm run build` omite cualquier paso cuyas entradas no hayan cambiado.

```
npm run verify             # VERIFICACIÓN completa (caché de Wireit):
                            #   puertas de calidad (build) + builds de release (rust, tauri)
npm run build              # solo puertas de calidad:
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # solo construye el bundle de la UI de administración (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (backend en Rust)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (app Tauri)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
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
npm run cargo:dylint       # lints personalizados de la empresa (nightly-2026-10-15)
npm run cargo:miri         # detección de seguridad de memoria / UB (nightly)
npm run cargo:nightly      # ambos: cargo:dylint + cargo:miri (caché de Wireit)

# Benchmarks (bajo demanda):
npm run bench              # benchmarks de CPU con criterion
npm run bench:callgrind    # benchmarks de conteo de instrucciones con gungraun (Callgrind)

# Perfilado (bajo demanda):
npm run profile:flamegraph # flamegraph de CPU
npm run profile:samply     # muestreador de CPU (profiler)
npm run profile:dhat       # perfilado de heap (feature dhat-heap)
```

## Tests

```
cargo test -p mcp-server    # pruebas unitarias de Rust
npm run test:e2e            # build:rust (Wireit) + pruebas e2e de Playwright
cargo run -p mcp-server --example uia2_live
                            # verificación end-to-end en vivo de UiAutomator2 en un
                            # dispositivo/emulador conectado (serial como primer argumento)
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # verificación en vivo del emparejamiento de Wireless debugging en un
                            # dispositivo real; el diálogo con el código de seis dígitos debe estar abierto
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
| [Rust](https://www.rust-lang.org/) | stable | Backend (83 herramientas MCP, host Tauri, proxy, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Solo UI frontend (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler de la UI de administración |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Orquestador de build con caché (conecta todos los pasos de `npm run build` / `verify`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Escaneo de CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Shell de escritorio para el panel de administración (reemplaza Electron) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | Auditoría de dependencias / licencias / seguridad (gate de Wireit) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | Detección de dependencias no usadas (gate de Wireit) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | Lints personalizados de la empresa (`tools/dylint/company_lints`, nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | Detección de seguridad de memoria / UB para código `unsafe` (nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | Benchmarks de CPU + detección de regresiones |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | Benchmarks de conteo de instrucciones (deterministas, sin ruido) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | Perfilado de CPU (visualización flamegraph) |
| [samply](https://github.com/mstange/samply) | 0.13.x | Muestreador de CPU (profiler) |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | Perfilado de heap + análisis de sitios de asignación |


## Configuración de WiFi en el inicio

- El asistente interactivo de configuración WiFi está disponible en el panel de administración (Tauri app).
- El emparejamiento y la conexión se realizan a través del asistente en la UI — no se requieren variables de entorno.

Ver [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) para más detalles.

## Selección de dispositivo (`serial`)

Las herramientas que ejecutan comandos en un dispositivo soportan un campo opcional `serial`.

### Comportamiento

- si proporcionas `serial` → el comando se dirige al dispositivo especificado,
- si omites `serial` y hay exactamente 1 `device` → el servidor lo selecciona automáticamente,
- si omites `serial` y hay más de 1 `device` → el servidor devuelve un error claro con una lista de seriales y un ejemplo.

Ejemplo de error:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

Ejecuta un comando en el contexto UID de la aplicación mediante `run-as`.

### Parámetros

- `packageName` (obligatorio) — p. ej. `com.example.myapp`
- `command` (obligatorio) — comando de shell ejecutado bajo `run-as`
- `serial` (opcional) — dispositivo de destino

### Ejemplo de uso

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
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

La documentación detallada de cada herramienta (parámetros, ejemplos) se incrusta directamente en el binario en tiempo de compilación (`include_dir!` / `include_str!` en `src-tauri/src/embedded.rs`). Los archivos fuente están en `docs/tools/` y disponibles en 12 idiomas:

- `docs/tools/en/` — English (source of truth, fallback)
- `docs/tools/ar/` — Arabic
- `docs/tools/de/` — German
- `docs/tools/es/` — Spanish
- `docs/tools/fr/` — French
- `docs/tools/hi/` — Hindi
- `docs/tools/ja/` — Japanese
- `docs/tools/ko/` — Korean
- `docs/tools/pl/` — Polish
- `docs/tools/pt/` — Portuguese
- `docs/tools/ru/` — Russian
- `docs/tools/zh/` — Chinese

Cuando la documentación localizada no está disponible, la herramienta recurre automáticamente al inglés.

## CI

`.github/workflows/ci.yml` se ejecuta en push/PR a `main` (con filtrado
por rutas) y también puede activarse manualmente:
- **Trabajo `test`** — `ubuntu-latest`: `npm ci`, `npm run build`
  (puertas de calidad de Wireit), `cargo fmt --check`, `cargo clippy`,
  `cargo deny check`, `cargo machete` y una ejecución instrumentada de
  `cargo nextest` utilizada tanto para la puerta de tests como para la
  puerta que exige un 100% de cobertura de líneas; `macos-latest` se une
  a la matriz en las etiquetas de versión
- **Trabajo `test-windows`** — `windows-2025-vs2026`: las mismas puertas,
  omitido cuando el diff no puede afectar a Windows (sin cambios en
  `src-tauri/`, en archivos de Cargo o en el workflow)
- **Trabajo `security-reports`** — `ubuntu-latest`: puerta bloqueante de
  análisis de CVE con Trivy, además de informes JSON + HTML como artefactos

Un fallo en cualquier trabajo pesado cancela toda la ejecución, de modo
que los demás trabajos se detienen inmediatamente en lugar de desperdiciar
minutos.
