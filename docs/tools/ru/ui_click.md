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

| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| selector | string | (или x/y) | XPath-селектор для поиска элемента |
| x | number | (или selector) | Координата X для прямого нажатия |
| y | number | (или selector) | Координата Y для прямого нажатия |
| serial | string | | Необязательный серийный номер устройства |

## Примеры

```json
{ "selector": "//node[@text='Login']" }
```

```json
{ "x": 540, "y": 960 }
```
