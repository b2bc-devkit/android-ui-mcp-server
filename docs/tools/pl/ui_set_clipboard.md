# ui_set_clipboard

Ustaw zawartość schowka Android na podaną wartość tekstową.

## Opis

Zapisuje podany tekst do schowka urządzenia. Tekst może następnie zostać wklejony przez użytkownika lub przez automatyzację używającą Ctrl+V / `ui_press_key paste`.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
| text | string | ✓ | Tekst do zapisania w schowku |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

```json
{ "text": "Hello from clipboard!" }
```
