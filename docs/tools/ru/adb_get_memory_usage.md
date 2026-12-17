# adb_get_memory_usage

Получить статистику использования памяти Android-приложением.

## Описание

Возвращает детализацию PSS (Proportional Set Size), включая нативную кучу, кучу Dalvik, графику, стек и общую память. Все значения указаны в килобайтах.

Использует `adb shell dumpsys meminfo <packageName>` под капотом.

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
