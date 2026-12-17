# ui_input_text

Wpisz tekst w aktualnie aktywnym lub zaznaczonym polu wprowadzania.

## Opis

Wysyła wprowadzany tekst do urządzenia. Może wskazać konkretny element za pomocą selektora lub wpisać tekst w aktualnie aktywnym polu, jeśli nie podano selektora.

Obsługuje natywne wprowadzanie Android oraz wprowadzanie w DOM WebView. W trybie WebView ustawia atrybut value i wywołuje zdarzenia input/change.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| text | string | ✓ | Tekst do wpisania |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
