# ui_webview

Взаимодействовать с содержимым WebView через Chrome DevTools Protocol (CDP).

## Описание

Предоставляет мультикомандный интерфейс для автоматизации веб-контента внутри Android WebView. Поддерживает подключение к конкретному WebView по имени пакета, выполнение JavaScript, запрос DOM-элементов, навигацию, создание скриншотов и чтение журналов консоли.

Этот инструмент позволяет автоматизировать веб-контент, недоступный через стандартный UIAutomator, включая гибридные приложения, встроенные браузеры, React Native, Cordova и другие веб-фреймворки UI.

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| command | string | ✓ | Один из: `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog` |
| limit | number |  | Количество последних строк журнала для `getConsoleLog` |
| packageName | string |  | Имя пакета для `connect`. Если опущено, автоматически подключается первый доступный WebView |
| script | string |  | Код JavaScript для `evaluate` |
| selector | string |  | CSS-селектор для `querySelector` / `click` |
| serial | string |  | Необязательный серийный номер устройства |
| text | string |  | Текст для `type` / `findByText` |
| url | string |  | URL для `navigate` |
<!-- TOOL_PARAMETERS_END -->

## Команды

| Команда | Описание |
|---------|-------------|
| `list` | Показать все доступные WebView для отладки |
| `connect` | Подключиться к конкретному WebView (по имени пакета) |
| `disconnect` | Отключиться от текущего WebView |
| `querySelector` | Найти элемент по CSS-селектору |
| `click` | Кликнуть по элементу по CSS-селектору |
| `type` | Ввести текст в активный элемент |
| `evaluate` | Выполнить JavaScript и вернуть результат |
| `getText` | Получить всё текстовое содержимое страницы |
| `findByText` | Найти элементы, содержащие указанный текст |
| `screenshot` | Сделать скриншот содержимого WebView |
| `getSource` | Получить полный HTML-исходник страницы |
| `navigate` | Перейти по URL |
| `getConsoleLog` | Получить захваченные записи журнала консоли |
| `clearConsoleLog` | Очистить буфер журнала консоли |

## Примеры

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
