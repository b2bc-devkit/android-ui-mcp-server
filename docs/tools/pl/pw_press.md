# pw_press

Naciśnij klawisz klawiatury w kontekście wybranego elementu w WebView.

## Opis

Lokalizuje element za pomocą wstrzykniętego silnika automatyzacji Playwright i naciska określony klawisz klawiatury. Przydatne do wysyłania formularzy (Enter), przełączania pól wyboru (Space) lub wyzwalania skrótów klawiszowych.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| selector | string | ✓ | — | Selektor w stylu Playwright dla elementu docelowego |
| key | string | ✓ | — | Klawisz klawiatury do naciśnięcia (np. `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| timeout | number | | domyślny przeglądarki | Limit czasu operacji Playwright w milisekundach |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Przykłady

```json
{ "selector": "input[type='text']", "key": "Enter" }
```

```json
{ "selector": "#search", "key": "Escape" }
```
