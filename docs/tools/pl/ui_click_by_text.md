# ui_click_by_text

Kliknij natywny element interfejsu dopasowując jego widoczny tekst.

## Opis

Przeszukuje aktualną hierarchię interfejsu w poszukiwaniu elementu, którego tekst lub content description pasuje do podanego ciągu, a następnie klika go. Obsługuje dokładne i częściowe dopasowanie tekstu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| text | string | ✓ | Tekst do dopasowania |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
