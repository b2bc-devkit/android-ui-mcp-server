# pw_set_value

Ustaw wartość elementu wejściowego w WebView używając selektora w stylu Playwright.

## Opis

Bezpośrednio ustawia właściwość `.value` elementu wejściowego za pomocą wstrzykniętego silnika automatyzacji Playwright i wywołuje odpowiednie zdarzenia (`input`, `change`). W przeciwieństwie do `pw_fill`, jest to niższego poziomu i może ominąć niektóre procedury obsługi zdarzeń na poziomie frameworka.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor w stylu Playwright |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| value | string | ✓ | Wartość do ustawienia na elemencie wejściowym |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Preferuj `pw_fill` dla pól React/Angular/Vue, aby prawidłowo wyzwolić detekcję zmian frameworka
- Użyj `pw_set_value`, gdy wymagane jest bezpośrednie przypisanie właściwości

## Przykłady

```json
{ "selector": "input#quantity", "value": "5" }
```
