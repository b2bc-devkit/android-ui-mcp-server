# ui_screenshot_element

Zrób zrzut ekranu konkretnego elementu interfejsu.

## Opis

Przechwytuje tylko obszar ekranu zajmowany przez element interfejsu zidentyfikowany przez podany selektor XPath. Zwraca obraz PNG zakodowany w base64 z wykadrowanego regionu elementu.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| selector | string | ✓ | Selektor XPath do zidentyfikowania elementu |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{ "selector": "//node[@resource-id='com.example:id/profileImage']" }
```

```json
{ "selector": "//node[@text='Submit']" }
```
