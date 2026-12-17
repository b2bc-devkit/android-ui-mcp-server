# ui_get_element_bounds

Pobierz prostokąt ograniczający i współrzędne środka elementu interfejsu.

## Opis

Przeszukuje hierarchię interfejsu w poszukiwaniu elementu pasującego do podanych kryteriów i zwraca jego granice ekranowe (`left`, `top`, `right`, `bottom`) oraz współrzędne środka (`centerX`, `centerY`).

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| xpath | string | ✓ | Surowy XPath, np. `//node[@text="OK"]` |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
