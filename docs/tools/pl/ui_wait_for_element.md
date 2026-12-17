# ui_wait_for_element

Czekaj, aż element interfejsu pojawi się na ekranie.

## Opis

Sprawdza w odstępach czasu, aż określony element stanie się widoczny lub zostanie osiągnięty limit czasu. Działa zarówno w natywnym trybie UIAutomator, jak i w trybie DOM WebView. Przydatne do oczekiwania po nawigacji, ładowaniu treści lub asynchronicznych zmianach stanu.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| selector | string | ✓ | — | Natywny: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:` lub zwykły tekst. Selektor CSS, gdy `webview: true` |
| timeoutMs | number | | 10000 | Maksymalny czas oczekiwania w milisekundach |
| webview | boolean | | false | Jeśli `true`, czekaj na selektor CSS w podłączonym DOM WebView |
| serial | string | | — | Opcjonalny numer seryjny urządzenia |

## Uwagi

- W trybie WebView należy najpierw wywołać `ui_webview connect`
- Zwraca informacje o elemencie (granice, atrybuty) po sukcesie
- Zwraca błąd, jeśli limit czasu zostanie osiągnięty bez znalezienia elementu

## Przykłady

```json
{ "selector": "@id:loadingSpinner", "timeoutMs": 15000 }
```

```json
{ "selector": ".dashboard-content", "webview": true, "timeoutMs": 10000 }
```
