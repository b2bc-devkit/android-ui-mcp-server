# ui_highlight_element

Wizualnie podświetl element interfejsu na ekranie urządzenia.

## Opis

Rysuje kolorową nakładkę lub obramowanie na elemencie interfejsu zidentyfikowanym przez XPath. Przydatne przy debugowaniu zrzutów ekranu — zrób zrzut ekranu po podświetleniu, aby wizualnie potwierdzić, który element był celem.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| xpath | string | ✓ | Selektor XPath identyfikujący element do podświetlenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
