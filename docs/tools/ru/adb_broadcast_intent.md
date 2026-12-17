# adb_broadcast_intent

Отправить Android broadcast intent через `adb shell am broadcast`.

## Описание

Отправляет broadcast intent приложению или всей системе. Полезно для запуска системных событий, тестирования broadcast-приёмников или вызова скрытого функционала, доступного через intents.

Поддерживает строковые, целочисленные, логические и дробные extras.

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| action | string | ✓ | Действие intent, например `android.intent.action.BOOT_COMPLETED` |
| extra | string |  | Необязательный строковый extra в формате 'key=value' (передаётся через --es) |
| serial | string |  | Серийный номер целевого устройства при подключении нескольких устройств |
<!-- TOOL_PARAMETERS_END -->

## Примеры

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
