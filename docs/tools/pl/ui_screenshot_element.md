# ui_screenshot_element

Zrób zrzut ekranu konkretnego elementu interfejsu.

## Opis

Przechwytuje tylko obszar ekranu zajmowany przez element interfejsu zidentyfikowany przez podany selektor XPath. Zwraca obraz PNG zakodowany w base64 z wykadrowanego regionu elementu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| xpath | string | ✓ | Selektor XPath do zidentyfikowania elementu |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
