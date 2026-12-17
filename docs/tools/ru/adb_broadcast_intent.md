# adb_broadcast_intent

Отправить Android broadcast intent через `adb shell am broadcast`.

## Описание

Отправляет broadcast intent приложению или всей системе. Полезно для запуска системных событий, тестирования broadcast-приёмников или вызова скрытого функционала, доступного через intents.

Поддерживает строковые, целочисленные, логические и дробные extras.

## Параметры

| Параметр | Тип | Обязательный | По умолчанию | Описание |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | Действие intent, например `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | Целевой пакет для ограничения broadcast |
| component | string | | — | Явный компонент, например `com.example.app/.MyReceiver` |
| extras | object | | — | Key-value extras (строки, числа, логические значения) |
| serial | string | | — | Серийный номер целевого устройства при подключении нескольких устройств |

## Примеры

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
