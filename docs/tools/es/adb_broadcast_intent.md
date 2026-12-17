# adb_broadcast_intent

Envía un broadcast intent de Android vía `adb shell am broadcast`.

## Descripción

Envía un broadcast intent a una aplicación o a todo el sistema. Útil para disparar eventos del sistema, probar receptores de broadcast o invocar funcionalidad oculta expuesta vía intents.

Soporta extras de tipo string, entero, booleano y float.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | Acción del intent, p. ej. `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | Paquete objetivo para restringir el broadcast |
| component | string | | — | Componente explícito, p. ej. `com.example.app/.MyReceiver` |
| extras | object | | — | Extras clave-valor (strings, números, booleanos) |
| serial | string | | — | Número de serie del dispositivo objetivo cuando hay múltiples dispositivos conectados |

## Ejemplos

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
