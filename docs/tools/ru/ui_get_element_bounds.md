# ui_get_element_bounds

Получить ограничивающий прямоугольник и центральные координаты элемента UI.

## Описание

Ищет в иерархии UI элемент, соответствующий заданным критериям, и возвращает его экранные границы (`left`, `top`, `right`, `bottom`) и центральные координаты (`centerX`, `centerY`).

## Параметры

| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| className | string | | Имя класса Android, например `android.widget.Button` |
| text | string | | Точное совпадение текста |
| resourceId | string | | Resource ID, например `com.example:id/submit` |
| contentDesc | string | | Content description / метка доступности |
| packageName | string | | Фильтр по имени пакета |
| xpath | string | | Сырое XPath, например `//node[@text="OK"]` |
| serial | string | | Необязательный серийный номер устройства |

Должен быть указан хотя бы один критерий фильтрации.

## Примеры

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
