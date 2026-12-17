# adb_start_activity

Inicia una Activity de Android vía `adb shell am start`.

## Descripción

Lanza una actividad usando intents explícitos (componente) o implícitos (acción/datos). Soporta extras de intent (string, entero, booleano), flags de intent y la espera hasta que la actividad se haya lanzado completamente.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| action | string |  | Acción del intent, p. ej. `android.intent.action.VIEW`. Usar solo o junto con `packageName`/`activity`. |
| component | string | ✓ | Nombre del componente, p. ej. 'com.example/.MainActivity' |
| data | string |  | URI de datos del intent, p. ej. `https://example.com` o `package:com.example.app`. |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados. |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
