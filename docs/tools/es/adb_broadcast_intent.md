# adb_broadcast_intent

Envía un broadcast intent de Android vía `adb shell am broadcast`.

## Descripción

Envía un broadcast intent a una aplicación o a todo el sistema. Útil para disparar eventos del sistema, probar receptores de broadcast o invocar funcionalidad oculta expuesta vía intents.

Soporta extras de tipo string, entero, booleano y float.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| action | string | ✓ | Acción del intent, p. ej. `android.intent.action.BOOT_COMPLETED` |
| extra | string |  | Extra de cadena opcional en formato 'key=value' (se pasa mediante --es) |
| serial | string |  | Número de serie del dispositivo objetivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
