# ui_click

Kliknij element interfejsu na urządzeniu Android.

## Opis

Klika element interfejsu zidentyfikowany przez selektor XPath lub stuka w konkretne współrzędne ekranu. Selektory XPath są ewaluowane względem aktualnego zrzutu hierarchii UIAutomator2.

### Typowe wzorce XPath

| Wzorzec | Przykład |
|---------|----------|
| Według tekstu | `//node[@text='Button Text']` |
| Według resource ID | `//node[@resource-id='com.example:id/submit']` |
| Według klasy | `//node[@class='android.widget.Button']` |
| Według content-desc | `//node[@content-desc='Menu']` |
| Połączone | `//node[@class='android.widget.Button' and @text='OK']` |
| Zawiera tekst | `//node[contains(@text, 'Hello')]` |

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| x | number |  | Współrzędna X dla bezpośredniego stuknięcia |
| xpath | string |  | Selektor XPath do znalezienia elementu |
| y | number |  | Współrzędna Y dla bezpośredniego stuknięcia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
