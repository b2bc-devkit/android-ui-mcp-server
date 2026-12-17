# pw_inject_script

Внедрить и выполнить JavaScript в подключённом WebView через Chrome DevTools Protocol.

## Описание

Выполняет произвольный JavaScript-код в контексте страницы WebView с использованием `Runtime.evaluate` из CDP. Поддерживает `await` для асинхронных операций. В отличие от `pw_eval`, скрипт выполняется напрямую без обёртывания в IIFE, что даёт полный контроль над контекстом выполнения.

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| script | string | ✓ | JavaScript-код для выполнения. Может использовать `await` |
| serial | string |  | Необязательный серийный номер устройства |
<!-- TOOL_PARAMETERS_END -->

## Примечания

- Скрипт выполняется в контексте страницы WebView с доступом к `window`, `document` и т.д.
- Поддерживает `await` на верхнем уровне (CDP обрабатывает асинхронное выполнение)
- Возвращаемое значение сериализуется и возвращается как результат

## Примеры

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
