# ui_grant_permission

Предоставить runtime-разрешение приложению через системный диалог или ADB.

## Описание

Пытается предоставить runtime-разрешение приложению. Сначала пытается найти и нажать соответствующую кнопку в видимом диалоге разрешений. Если диалог отсутствует, используется `adb shell pm grant` в качестве запасного варианта.

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| package | string | ✓ | Имя пакета приложения, например `com.example.myapp` |
| permission | string | ✓ | Полное имя разрешения, например `android.permission.CAMERA` |
| serial | string |  | Необязательный серийный номер устройства |
<!-- TOOL_PARAMETERS_END -->

## Примеры

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```
<!-- TOOL_EXAMPLES_END -->
