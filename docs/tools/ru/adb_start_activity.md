# adb_start_activity

Запустить Android Activity через `adb shell am start`.

## Описание

Запускает activity с использованием явных (component) или неявных (action/data) intents. Поддерживает intent extras (строка, целое число, логическое значение), флаги intent и ожидание полного запуска activity.

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| action | string |  | Действие intent, например `android.intent.action.VIEW`. Используется отдельно или вместе с `packageName`/`activity`. |
| component | string | ✓ | Имя компонента, например 'com.example/.MainActivity' |
| data | string |  | URI данных intent, например `https://example.com` или `package:com.example.app`. |
| serial | string |  | Необязательный серийный номер устройства при подключении нескольких устройств. |
<!-- TOOL_PARAMETERS_END -->

## Примеры

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
