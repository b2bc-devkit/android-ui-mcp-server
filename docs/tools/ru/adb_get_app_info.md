# adb_get_app_info

Получить подробную информацию об установленном Android-приложении.

## Описание

Возвращает имя версии, код версии, путь установки, каталог данных, split APK и заявленные разрешения. Использует `adb shell dumpsys package` и `adb shell pm path` под капотом.

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| package | string | ✓ | Имя пакета приложения, например `com.example.myapp` |
| serial | string |  | Необязательный серийный номер устройства при подключении нескольких устройств |
<!-- TOOL_PARAMETERS_END -->

## Примеры

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
