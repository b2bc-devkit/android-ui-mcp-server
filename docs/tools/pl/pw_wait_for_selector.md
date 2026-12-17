# pw_wait_for_selector

Czekaj na pojawienie się elementu pasującego do selektora w stylu Playwright w WebView.

## Opis

Używa wstrzykniętego silnika automatyzacji Playwright do odpytywania, aż określony element osiągnie pożądany stan (`attached` lub `visible`). Rzuca błąd po przekroczeniu limitu czasu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Domyślnie | Opis |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selektor w stylu Playwright |
| serial | string |  | — | Opcjonalny numer seryjny urządzenia |
| timeoutMs | number |  | `5000` | Limit czasu CDP RPC w milisekundach. Zwiększ, gdy WebView lub strona wolno odpowiada |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- `attached` — element istnieje w DOM (może być ukryty)
- `visible` — element jest widoczny w obszarze widoku

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
