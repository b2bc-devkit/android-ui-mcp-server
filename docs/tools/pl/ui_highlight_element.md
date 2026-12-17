# ui_highlight_element

Wizualnie podświetl element interfejsu na ekranie urządzenia.

## Opis

Rysuje kolorową nakładkę lub obramowanie na elemencie interfejsu zidentyfikowanym przez XPath. Przydatne przy debugowaniu zrzutów ekranu — zrób zrzut ekranu po podświetleniu, aby wizualnie potwierdzić, który element był celem.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| selector | string | ✓ | Selektor XPath identyfikujący element do podświetlenia |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{ "selector": "//node[@text='Login']" }
```
