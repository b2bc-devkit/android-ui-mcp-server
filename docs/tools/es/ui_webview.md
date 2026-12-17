# ui_webview

Interactuar con el contenido de WebView usando el Chrome DevTools Protocol (CDP).

## Descripción

Proporciona una interfaz de múltiples comandos para automatizar contenido web dentro de WebViews de Android. Admite la conexión a un WebView específico por nombre de paquete, ejecución de JavaScript, consulta de elementos DOM, navegación, capturas de pantalla y lectura de registros de consola.

Esta herramienta permite la automatización de contenido web que no es accesible a través de UIAutomator estándar, incluyendo apps híbridas, navegadores integrados, React Native, Cordova y otros frameworks de UI basados en web.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| command | string | ✓ | Uno de: `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog` |
| limit | number |  | Número de líneas de registro recientes para `getConsoleLog` |
| packageName | string |  | Nombre del paquete para `connect`. Si se omite, se conecta automáticamente al primer WebView disponible |
| script | string |  | Código JavaScript para `evaluate` |
| selector | string |  | Selector CSS para `querySelector` / `click` |
| serial | string |  | Número de serie opcional del dispositivo |
| text | string |  | Texto para `type` / `findByText` |
| url | string |  | URL para `navigate` |
<!-- TOOL_PARAMETERS_END -->

## Comandos

| Comando | Descripción |
|---------|-------------|
| `list` | Listar todos los WebViews disponibles para depuración |
| `connect` | Conectar a un WebView específico (por nombre de paquete) |
| `disconnect` | Desconectar del WebView actual |
| `querySelector` | Encontrar elemento por selector CSS |
| `click` | Hacer clic en elemento por selector CSS |
| `type` | Escribir texto en el elemento enfocado |
| `evaluate` | Ejecutar JavaScript y devolver el resultado |
| `getText` | Obtener todo el contenido de texto de la página |
| `findByText` | Encontrar elementos que contienen texto específico |
| `screenshot` | Tomar captura de pantalla del contenido del WebView |
| `getSource` | Obtener el código fuente HTML completo de la página |
| `navigate` | Navegar a una URL |
| `getConsoleLog` | Obtener las entradas de registro de consola capturadas |
| `clearConsoleLog` | Limpiar el búfer de registro de consola |

## Ejemplos

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
