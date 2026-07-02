# pw_click

Kliknij element w WebView używając selektora w stylu Playwright.

## Opis

Lokalizuje element za pomocą wstrzykniętego silnika automatyzacji Playwright, a następnie klika go. Obsługuje wszystkie typy selektorów Playwright, w tym CSS, XPath, tekstowe i oparte na rolach.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| selector | string | ✓ | — | Selektor w stylu Playwright (CSS, XPath, `text=`, `role=`, itp.) |
| timeout | number | | domyślny przeglądarki | Limit czasu operacji Playwright w milisekundach |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach. Zwiększ, gdy WebView lub strona wolno odpowiada |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (użyj `ui_webview connect` lub najpierw dowolnego narzędzia `pw_*`)
- Użyj `timeout`, aby kontrolować, jak długo Playwright czeka na klikalność elementu
- Użyj `timeoutMs`, aby kontrolować, jak długo czekać na odpowiedź wstrzykniętego skryptu

## Przykłady

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
