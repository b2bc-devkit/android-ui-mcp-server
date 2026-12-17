# ui_scroll_to

Przewiń ekran lub przewijalny kontener, aby przenieść element w widoczny obszar.

## Opis

Przewija w określonym kierunku, aż element docelowy stanie się widoczny, lub przewija do konkretnego elementu zidentyfikowanego przez selektor. Obsługuje natywne przewijalne kontenery interfejsu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| xpath | string | ✓ | Selektor XPath elementu docelowego, do którego należy przewinąć |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
