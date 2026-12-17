# ui_grant_permission

Предоставить runtime-разрешение приложению через системный диалог или ADB.

## Описание

Пытается предоставить runtime-разрешение приложению. Сначала пытается найти и нажать соответствующую кнопку в видимом диалоге разрешений. Если диалог отсутствует, используется `adb shell pm grant` в качестве запасного варианта.

## Параметры

| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Имя пакета приложения, например `com.example.myapp` |
| permission | string | ✓ | Полное имя разрешения, например `android.permission.CAMERA` |
| serial | string | | Необязательный серийный номер устройства |

## Примеры

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.ACCESS_FINE_LOCATION"
}
```
