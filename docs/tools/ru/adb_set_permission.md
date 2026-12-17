# adb_set_permission

Предоставить или отозвать runtime-разрешение Android для установленного приложения.

## Описание

Использует `adb shell pm grant/revoke <package> <permission>` под капотом. Разрешение должно быть заявлено в `AndroidManifest.xml` приложения. Этот инструмент работает только с разрешениями типа `dangerous` (runtime-разрешения); обычные и подписные разрешения нельзя изменить таким способом.

## Параметры

| Параметр | Тип | Обязательный | По умолчанию | Описание |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Имя пакета приложения, например `com.example.myapp` |
| permission | string | ✓ | — | Полное имя разрешения, например `android.permission.CAMERA` |
| action | string | | `grant` | `grant` для предоставления разрешения, `revoke` для отзыва |
| serial | string | | — | Необязательный серийный номер устройства при подключении нескольких устройств |

## Примеры

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
