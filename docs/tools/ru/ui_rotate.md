# ui_rotate

Повернуть экран устройства.

## Описание

Устанавливает ориентацию экрана в портретный, ландшафтный режим или режим автоматического поворота.

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| direction | string | ✓ | Целевое направление поворота. Допустимые значения: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | Необязательный серийный номер устройства |
<!-- TOOL_PARAMETERS_END -->

## Примеры

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
