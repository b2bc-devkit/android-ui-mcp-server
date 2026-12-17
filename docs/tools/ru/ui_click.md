# ui_click

Кликнуть по элементу UI на Android-устройстве.

## Описание

Выполняет клик по элементу UI, найденному с помощью XPath-селектора, или нажатие по указанным координатам экрана. XPath-селекторы вычисляются на основе актуального дампа иерархии UI UIAutomator2.

### Частые XPath-шаблоны

| Шаблон | Пример |
|---------|---------|
| По тексту | `//node[@text='Button Text']` |
| По resource ID | `//node[@resource-id='com.example:id/submit']` |
| По классу | `//node[@class='android.widget.Button']` |
| По content-desc | `//node[@content-desc='Menu']` |
| Комбинированный | `//node[@class='android.widget.Button' and @text='OK']` |
| Содержит текст | `//node[contains(@text, 'Hello')]` |

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| serial | string |  | Необязательный серийный номер устройства |
| x | number |  | Координата X для прямого нажатия |
| xpath | string |  | XPath-селектор для поиска элемента |
| y | number |  | Координата Y для прямого нажатия |
<!-- TOOL_PARAMETERS_END -->

## Примеры

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
