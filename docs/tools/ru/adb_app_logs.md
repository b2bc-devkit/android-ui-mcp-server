# adb_app_logs

Получить подробные, категоризированные логи от Android-приложения.

## Описание

Извлекает логи из нескольких источников и организует их по категориям: логи приложения Java/Kotlin, логи консоли JavaScript из WebView/React Native/Capacitor, нативные логи C/C++ NDK, системные логи (ActivityManager, PackageManager) и логи сбоев (FATAL EXCEPTIONS, ANR, нативные сбои).

Поддерживает инкрементальный опрос (`incrementalMode`), позволяя получать только логи с момента последнего вызова — полезно для непрерывного мониторинга без дублирования записей.

Фильтрация логов использует `adb logcat` с фильтрацией по PID, производной от имени пакета, что гарантирует возврат только логов целевого приложения.

## Параметры

| Параметр | Тип | Обязательный | По умолчанию | Описание |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Имя пакета приложения, например `com.example.myapp` |
| lines | number | | 200 | Максимальное количество строк лога на категорию |
| logLevel | string | | `DEBUG` | Минимальный уровень: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Включить логи приложения Java/Kotlin |
| includeWebViewLogs | boolean | | true | Включить логи консоли JS из WebView/React Native |
| includeNativeLogs | boolean | | true | Включить нативные логи C/C++ NDK |
| includeSystemLogs | boolean | | true | Включить системные логи, относящиеся к приложению |
| includeCrashLogs | boolean | | true | Включить логи сбоев и трассировки стека |
| since | string | | — | Возвращать только логи с этой временной метки (например, `"MM-DD HH:MM:SS.mmm"` или относительное значение вроде `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Возвращать только логи с момента последнего вызова этого инструмента для данного пакета |
| clearBuffer | boolean | | false | Очистить буфер logcat перед чтением |
| serial | string | | — | Серийный номер целевого устройства при подключении нескольких устройств |

## Примечания

- Логи WebView могут содержать дубликаты, если одновременно включены `includeWebViewLogs` и `includeAppLogs`.
- `incrementalMode` отслеживает временную метку последнего опроса для каждого пакета в памяти в течение времени жизни сессии MCP-сервера.
- Используйте `since` для одноразовых исторических запросов; используйте `incrementalMode` для повторяющихся циклов опроса.

## Примеры

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
