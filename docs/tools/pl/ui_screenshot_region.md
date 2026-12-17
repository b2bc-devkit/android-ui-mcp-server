# ui_screenshot_region

Przechwyć zrzut ekranu określonego regionu ekranu.

## Opis

Robi zrzut całego ekranu i kadruje go do określonego regionu w pikselach. Zwraca obraz PNG zakodowany w base64. Przydatne do przechwytywania konkretnych obszarów bez potrzeby selektora elementu interfejsu.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| x | number | ✓ | Lewa krawędź regionu w pikselach |
| y | number | ✓ | Górna krawędź regionu w pikselach |
| width | number | ✓ | Szerokość regionu w pikselach |
| height | number | ✓ | Wysokość regionu w pikselach |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{ "x": 0, "y": 0, "width": 540, "height": 200 }
```
