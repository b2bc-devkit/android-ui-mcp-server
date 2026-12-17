# pw_set_value

Ustaw wartość elementu wejściowego w WebView używając selektora w stylu Playwright.

## Opis

Bezpośrednio ustawia właściwość `.value` elementu wejściowego za pomocą wstrzykniętego silnika automatyzacji Playwright i wywołuje odpowiednie zdarzenia (`input`, `change`). W przeciwieństwie do `pw_fill`, jest to niższego poziomu i może ominąć niektóre procedury obsługi zdarzeń na poziomie frameworka.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| selector | string | ✓ | — | Selektor w stylu Playwright |
| value | string | ✓ | — | Wartość do ustawienia na elemencie wejściowym |
| timeout | number | | domyślny przeglądarki | Limit czasu operacji Playwright w milisekundach |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Uwagi

- Preferuj `pw_fill` dla pól React/Angular/Vue, aby prawidłowo wyzwolić detekcję zmian frameworka
- Użyj `pw_set_value`, gdy wymagane jest bezpośrednie przypisanie właściwości

## Przykłady

```json
{ "selector": "input#quantity", "value": "5" }
```
