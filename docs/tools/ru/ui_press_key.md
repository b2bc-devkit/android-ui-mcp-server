# ui_press_key

Отправить событие клавиши на Android-устройство.

## Описание

Отправляет событие `KEYCODE_*` через `adb shell input keyevent`. Поддерживает именованные клавиши (например, `home`, `back`, `enter`, `volume_up`) и прямые числовые коды клавиш.

### Распространённые имена клавиш

| Клавиша | Описание |
|-----|-------------|
| `home` | Кнопка Home (KEYCODE_HOME) |
| `back` | Кнопка Back (KEYCODE_BACK) |
| `enter` | Клавиша Enter |
| `space` | Пробел |
| `delete` / `backspace` | Delete/Backspace |
| `volume_up` / `volume_down` | Клавиши громкости |
| `power` | Кнопка питания |
| `dpad_up/down/left/right` | Навигация D-pad |
| `copy` / `paste` / `cut` | Ярлыки буфера обмена |
| `screenshot` | Клавиша скриншота |
| `app_switch` | Клавиша недавних приложений |
| `escape` | Клавиша Escape |

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| keycode | string | ✓ | Имя клавиши (см. таблицу) или числовой код клавиши Android |
| serial | string |  | Необязательный серийный номер устройства |
<!-- TOOL_PARAMETERS_END -->

## Примеры

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
