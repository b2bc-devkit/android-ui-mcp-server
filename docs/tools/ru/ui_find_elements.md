# ui_find_elements

Найти все элементы UI, соответствующие заданным критериям, в текущей иерархии представления.

## Описание

Ищет в иерархии UI UIAutomator2 (или DOM WebView) элементы, соответствующие одному или нескольким критериям. Поддерживает фильтры по XPath, имени класса, тексту, resource ID, content description, имени пакета и кликабельности.

Если `webview: true`, выполняет запрос к DOM подключённого WebView с использованием CSS-селектора.

## Параметры

| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| xpath | string | | Сырое XPath-выражение. Элементы — это теги `<node>`: `//node[@class="..."]` |
| className | string | | Имя класса Android, например `android.widget.Button` |
| text | string | | Точное совпадение текста |
| textContains | string | | Частичное совпадение текста (подстрока) |
| resourceId | string | | Resource ID, например `com.example:id/submit` |
| contentDesc | string | | Content description / метка доступности |
| packageName | string | | Фильтр по имени пакета, например `com.example.app` |
| clickable | boolean | | Возвращать только кликабельные элементы |
| maxResults | number | | Максимальное количество возвращаемых элементов (по умолчанию: 50) |
| webview | boolean | | Искать в DOM подключённого WebView вместо нативного UI |
| cssSelector | string | | CSS-селектор для режима WebView (используется при `webview: true`) |
| serial | string | | Необязательный серийный номер устройства (только для нативного режима UI) |

## Примеры

Найти все кнопки:
```json
{ "className": "android.widget.Button" }
```

Найти по тексту:
```json
{ "text": "Login" }
```

Найти в WebView по CSS:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
