# adb_set_permission

Предоставить или отозвать runtime-разрешение Android для установленного приложения.

## Описание

Использует `adb shell pm grant/revoke <package> <permission>` под капотом. Разрешение должно быть заявлено в `AndroidManifest.xml` приложения. Этот инструмент работает только с разрешениями типа `dangerous` (runtime-разрешения); обычные и подписные разрешения нельзя изменить таким способом.

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| action | string | ✓ | `grant` для предоставления разрешения, `revoke` для отзыва |
| package | string | ✓ | Имя пакета приложения, например `com.example.myapp` |
| permission | string | ✓ | Полное имя разрешения, например `android.permission.CAMERA` |
| serial | string |  | Необязательный серийный номер устройства при подключении нескольких устройств |
<!-- TOOL_PARAMETERS_END -->

## Примеры

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
