# adb_start_activity

Inicia una Activity de Android vía `adb shell am start`.

## Descripción

Lanza una actividad usando intents explícitos (componente) o implícitos (acción/datos). Soporta extras de intent (string, entero, booleano), flags de intent y la espera hasta que la actividad se haya lanzado completamente.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| packageName | string | (o action) | Nombre del paquete de la aplicación, p. ej. `com.example.myapp`. Requerido a menos que se establezca `action`. |
| activity | string | | Nombre de la clase de la actividad, p. ej. `.MainActivity` o `com.example.app.MainActivity`. Se combina con `packageName` para formar el componente. |
| action | string | | Acción del intent, p. ej. `android.intent.action.VIEW`. Usar solo o junto con `packageName`/`activity`. |
| data | string | | URI de datos del intent, p. ej. `https://example.com` o `package:com.example.app`. |
| extras | object | | Pares clave-valor para pasar como extras de tipo string. Los números se pasan como `--ei`, los booleanos como `--ez`. |
| flags | string | | Flags de intent en hexadecimal, p. ej. `0x10000000` (FLAG_ACTIVITY_NEW_TASK). |
| waitForLaunch | boolean | | Si es `true`, incluye el flag `-W` para que el comando espere hasta que la actividad se haya lanzado completamente. |
| serial | string | | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados. |

## Ejemplos

Abrir una actividad específica:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

Abrir una URL:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

Abrir ajustes de la aplicación:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

Pasar extras:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
