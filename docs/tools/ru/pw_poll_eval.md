# pw_poll_eval

Многократный запуск pw_eval до выполнения условия остановки или достижения maxIterations.

## Описание

Многократно вычисляет JavaScript-выражение в WebView до тех пор, пока не будет выполнено условие остановки или достигнуто `maxIterations`. Условие остановки — это JavaScript-логическое выражение, вычисляемое с локальной переменной `result` из текущей итерации. Полезно для ожидания асинхронных изменений состояния, которые невозможно отследить с помощью однократного eval.

## Параметры

| Параметр | Тип | Обязательный | По умолчанию | Описание |
|-----------|------|----------|---------|-------------|
| expression | string | да | — | JavaScript-выражение, выполняемое в каждой итерации |
| stopCondition | string | да | — | JavaScript-логическое выражение, вычисляемое с локальной переменной `result` из текущей итерации |
| maxIterations | number | да | — | Максимальное количество итераций опроса |
| intervalMs | number | да | — | Задержка между итерациями в миллисекундах |
| returnAll | boolean | | false | Если true, возвращает все результаты итераций; иначе только последний |
| timeoutMs | number | | 30000 | Тайм-аут RPC на итерацию для evaluate |
| packageName | string | | — | Необязательное имя пакета для явного выбора WebView |

## Примечания

- Требуется активное подключение WebView (сначала используйте `ui_webview connect` или любой инструмент `pw_*`)
- Выражение `stopCondition` имеет доступ к локальной переменной `result`, привязанной к значению текущей итерации
- Используйте `returnAll: true` для inspect полной истории опроса

## Примеры

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
