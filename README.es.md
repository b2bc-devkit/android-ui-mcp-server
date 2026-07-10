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

Cada herramienta se implementa como una clase que implementa la interfaz `McpTool` (ver `src/tools/McpTool.ts`), siguiendo una convención tipo Java: **una clase = un archivo**, nombre del archivo = nombre de la clase (PascalCase), p. ej. `DevicesTool.ts` → `adb_devices`.

```
src/tools/
├── McpTool.ts            # Interfaz común
├── registry.ts           # Registro central de todas las herramientas
├── invocationContext.ts  # Contexto AsyncLocalStorage para logging
├── toolProgress.ts       # Reporte de progreso
├── adb/                  # 22 herramientas ADB
├── ui/                   # 32 herramientas UI
└── pw/                   # 28 herramientas Playwright/WebView
```

### UI de administración e i18n

La interfaz web (panel de administración) se encuentra en `ui/src/`. Ha sido reconstruida sobre una
arquitectura modular de React 19 — cada componente, hook y util es un archivo
separado con JSDoc.

```
ui/src/
├── App.tsx               # Componente raíz — conecta hooks y componentes (~600 líneas)
├── types.ts              # Tipos compartidos (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internacionalización (12 idiomas)
│   ├── index.ts          #   Agregador de bundles, t(), detectLocale()
│   ├── types.ts          #   Tipos Locale, LocaleOption
│   └── ui/               #   Cadenas de UI (~160 claves × 12 idiomas, en = fuente de verdad)
├── hooks/                # Hooks de React (cada estado/lógica en un archivo separado)
│   ├── useSocket.ts      #   Conexión Socket.io + eventos diagnostic-snapshot/log
│   ├── useBootstrap.ts   #   Fetch inicial /bootstrap (TanStack Query)
│   ├── useWizard.ts      #   Estado del asistente + manejadores de API (transport, pairing, connect)
│   ├── useSessions.ts    #   Gestión de sesiones (disconnect, reconnect, quick-reconnect)
│   ├── useConsole.ts     #   Auto-scroll de consola + ref de SimpleBar
│   ├── useConnectLookup.ts # Animación de desvanecimiento de alerta de connect-lookup
│   └── useTools.ts       #   Expansión de herramientas + fetch de docs MD
├── components/           # Componentes de UI (un archivo = un componente)
│   ├── Header.tsx        #   Encabezado (logo, ADB, idioma, tema, pin)
│   ├── InfoSection.tsx   #   Banner de estado/información
│   ├── SessionsList.tsx  #   Sesiones activas + reconexión rápida
│   ├── Wizard.tsx        #   Asistente de emparejamiento de 4 pasos (USB/WiFi/QR/Manual/Connect)
│   ├── AgentsList.tsx    #   Agentes de IA con insignias
│   ├── ToolProgress.tsx  #   Historial de llamadas con barras de progreso
│   ├── ToolsList.tsx     #   Lista de herramientas con docs MD e historial
│   └── Diagnostics.tsx   #   Panel de diagnóstico (consola, fase, socket, logs)
└── utils/                # Funciones auxiliares puras (sin dependencia de React)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

El bundle en inglés (`i18n/ui/en.ts`) es la fuente de verdad para las claves de UI — otros
idiomas heredan las claves faltantes de `en` en tiempo de ejecución. Las claves son type-safe
(`UiStrings = typeof en`), por lo que un error tipográfico en una clave es detectado por `tsc` en tiempo de compilación.

### Electron

El panel de administración se ejecuta en una aplicación **Electron** dedicada (v43) en lugar del
navegador predeterminado del sistema. El servidor MCP es el proceso principal — después del inicio
y la selección de un puerto HTTP, lanza el proceso Electron como un proceso hijo
desacoplado (`stdio: 'ignore'`), que lee el puerto de un archivo temporal y carga
`http://127.0.0.1:{port}/`. Esto mantiene el stdio del servidor conectado al agente de IA
(protocolo MCP), mientras Electron se ejecuta independientemente como la ventana de UI.

Cuando Electron no está disponible (p. ej. CI, entornos headless), el servidor
abre automáticamente el navegador predeterminado como respaldo.

```
electron/
└── launcher.cjs        # Proceso principal de Electron — único punto de entrada, inicia servidor + abre dashboard
```

## Build

```
npm run build         # vite build (UI) + tsc (servidor) + knip + trivy:scan (puertas bloqueantes)
npm run build:ui      # solo construye el bundle de la UI de administración
npm run build:full    # build (igual que build, mantenido por compatibilidad hacia atrás)
npm run knip          # análisis de código muerto independiente (knip)
npm run dev           # ejecuta el servidor en modo dev (tsx, auto-lanza Electron)
npm start             # ejecuta el servidor compilado (node dist/index.js, auto-lanza Electron)
npm run electron      # ejecuta Electron independientemente (se conecta a un servidor ya en ejecución)
```

## Tests

```
npm test             # suite completa (vitest run); e2e se omite sin MCP_TEST_SERIAL
npm run test:watch   # modo watch
npm run test:coverage
npm run test:emulator  # inicia un emulador AVD y ejecuta las pruebas completas (e2e + test agent)
npm run test:device    # selecciona un dispositivo real y ejecuta las pruebas completas
```

Ver [AGENTS.md](AGENTS.md) para más detalles.

## Seguridad (análisis CVE con Trivy)

El proyecto usa [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) para ejecutar el escáner de vulnerabilidades [Trivy](https://aquasecurity.github.io/trivy/) de Aqua Security. `trivy-scan` descarga el binario oficial de Trivy para tu SO/CPU en el primer uso, verifica su checksum SHA-256 y lo almacena en caché en tu directorio de caché de usuario. No se requiere instalación manual.

Existe una única tarea `npm run trivy:scan`, configurada a través de `trivy.yaml`.

```
npm run trivy:scan  # análisis HIGH/CRITICAL (salida en tabla); configurado via trivy.yaml
```

En CI (`.github/workflows/ci.yml`), el job `test` ejecuta la build completa de Wireit incluyendo `trivy:scan` como puerta bloqueante, y un job `security-reports` separado genera informes JSON + HTML como artefactos.

## Análisis de código muerto (Knip)

El proyecto utiliza [Knip](https://knip.dev/) para detectar archivos, exports, dependencias y tipos no utilizados.
Knip es un **paso bloqueante** en `npm run build` (después de `tsc`), por lo que cualquier código muerto hará fallar el build
tanto localmente como en CI.

```
npm run knip              # análisis independiente (código de salida 1 si se encuentran problemas)
npx knip --no-exit-code   # reporte sin código de salida
```

La configuración se encuentra en `knip.json`. Puntos de entrada: `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(knip detecta automáticamente `src/index.ts` y `ui/src/main.tsx` desde `package.json`/`tsconfig.json`).

## Bibliotecas y herramientas

El proyecto está construido sobre una cadena de herramientas moderna y optimizada para la CPU. Bibliotecas y herramientas clave:

| Herramienta | Versión | Rol |
|-------------|---------|-----|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Servidor + UI con seguridad de tipos (modo strict) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler del panel de administración (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | Ejecutor de pruebas (unitarias + contrato + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + formato (reemplaza ESLint/Prettier, reglas `all` + nursery) |
| [Knip](https://knip.dev/) | 6.x | Análisis de código muerto (paso de build bloqueante) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Orquestador de build con caché (conecta los pasos de `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Escaneo de CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Electron](https://www.electronjs.org/) | 43.x | Shell de escritorio para el panel de administración |

Todos los pasos del build (`tsc`, `vite`, `knip`, `biome:check`, `trivy:scan`)
están conectados a través de Wireit y se ejecutan como un único `npm run build` con caché y ejecución paralela.

## Configuración de WiFi en el inicio

- Por defecto, el asistente interactivo de WiFi de inicio **siempre se ejecuta** al iniciar el MCP y abre la UI web en un navegador.
- Puedes desactivarlo explícitamente con `ADB_WIFI_STARTUP_PROMPT=0` (o `false` / `no` / `off`).
- Cuando el asistente está desactivado (`ADB_WIFI_STARTUP_PROMPT=0`), el servidor puede usar variables de entorno (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) sin abrir la UI.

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
- El tiempo de espera de la cola se puede cambiar mediante `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (predeterminado `20000`).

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
