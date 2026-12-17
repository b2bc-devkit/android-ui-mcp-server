# ui_find_elements

Znajdź wszystkie elementy interfejsu pasujące do podanych kryteriów w aktualnej hierarchii widoków.

## Opis

Przeszukuje hierarchię UIAutomator2 (lub DOM WebView) w poszukiwaniu elementów pasujących do jednego lub więcej kryteriów. Obsługuje XPath, nazwę klasy, tekst, resource ID, content description, nazwę pakietu oraz filtry klikalności.

Gdy `webview: true`, odpytuje połączony DOM WebView używając selektora CSS.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia (tylko tryb natywnego interfejsu) |
| xpath | string | ✓ | Surowe wyrażenie XPath. Elementy to tagi `<node>`: `//node[@class="..."]` |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
