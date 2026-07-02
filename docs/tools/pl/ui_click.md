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

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| selector | string | (lub x/y) | Selektor XPath do znalezienia elementu |
| x | number | (lub selector) | Współrzędna X dla bezpośredniego stuknięcia |
| y | number | (lub selector) | Współrzędna Y dla bezpośredniego stuknięcia |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{ "selector": "//node[@text='Login']" }
```

```json
{ "x": 540, "y": 960 }
```
