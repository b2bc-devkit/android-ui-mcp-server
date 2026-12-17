# adb_start_activity

Запустить Android Activity через `adb shell am start`.

## Описание

Запускает activity с использованием явных (component) или неявных (action/data) intents. Поддерживает intent extras (строка, целое число, логическое значение), флаги intent и ожидание полного запуска activity.

## Параметры

| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| packageName | string | (или action) | Имя пакета приложения, например `com.example.myapp`. Обязательно, если не задан `action`. |
| activity | string | | Имя класса activity, например `.MainActivity` или `com.example.app.MainActivity`. Объединяется с `packageName` для формирования компонента. |
| action | string | | Действие intent, например `android.intent.action.VIEW`. Используется отдельно или вместе с `packageName`/`activity`. |
| data | string | | URI данных intent, например `https://example.com` или `package:com.example.app`. |
| extras | object | | Пары ключ-значение для передачи в качестве строковых extras. Числа передаются как `--ei`, логические значения как `--ez`. |
| flags | string | | Флаги intent в шестнадцатеричном формате, например `0x10000000` (FLAG_ACTIVITY_NEW_TASK). |
| waitForLaunch | boolean | | Если `true`, добавляется флаг `-W`, чтобы команда дожидалась полного запуска activity. |
| serial | string | | Необязательный серийный номер устройства при подключении нескольких устройств. |

## Примеры

Открыть конкретную activity:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

Открыть URL:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

Открыть настройки приложения:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

Передать extras:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
