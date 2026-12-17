# pw_wait_for_selector

Czekaj na pojawienie się elementu pasującego do selektora w stylu Playwright w WebView.

## Opis

Używa wstrzykniętego silnika automatyzacji Playwright do odpytywania, aż określony element osiągnie pożądany stan (`attached` lub `visible`). Rzuca błąd po przekroczeniu limitu czasu.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| selector | string | ✓ | — | Selektor w stylu Playwright |
| timeout | number | | domyślny przeglądarki | Limit czasu operacji Playwright w milisekundach |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach. Zwiększ, gdy WebView lub strona wolno odpowiada |
| state | string | | — | `attached` lub `visible`. Domyślnie wartość domyślna Playwright (`visible`) |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Uwagi

- `attached` — element istnieje w DOM (może być ukryty)
- `visible` — element jest widoczny w obszarze widoku

## Przykłady

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
