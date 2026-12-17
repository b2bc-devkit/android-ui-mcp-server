# ui_screenshot_region

Przechwyć zrzut ekranu określonego regionu ekranu.

## Opis

Robi zrzut całego ekranu i kadruje go do określonego regionu w pikselach. Zwraca obraz PNG zakodowany w base64. Przydatne do przechwytywania konkretnych obszarów bez potrzeby selektora elementu interfejsu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| height | number | ✓ | Wysokość regionu w pikselach |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| width | number | ✓ | Szerokość regionu w pikselach |
| x | number | ✓ | Lewa krawędź regionu w pikselach |
| y | number | ✓ | Górna krawędź regionu w pikselach |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
