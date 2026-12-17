# ui_wait_for_element

Czekaj, aż element interfejsu pojawi się na ekranie.

## Opis

Sprawdza w odstępach czasu, aż określony element stanie się widoczny lub zostanie osiągnięty limit czasu. Działa zarówno w natywnym trybie UIAutomator, jak i w trybie DOM WebView. Przydatne do oczekiwania po nawigacji, ładowaniu treści lub asynchronicznych zmianach stanu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| timeoutMs | number |  | Maksymalny czas oczekiwania w milisekundach |
| xpath | string | ✓ | Natywny: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:` lub zwykły tekst. Selektor CSS, gdy `webview: true` |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- W trybie WebView należy najpierw wywołać `ui_webview connect`
- Zwraca informacje o elemencie (granice, atrybuty) po sukcesie
- Zwraca błąd, jeśli limit czasu zostanie osiągnięty bez znalezienia elementu

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
