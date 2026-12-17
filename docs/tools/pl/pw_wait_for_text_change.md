# pw_wait_for_text_change

Czeka, aż tekst elementu spełni warunki contains/notContains.

## Opis

Odpytuje treść tekstową elementu w WebView w konfigurowalnych odstępach czasu, aż warunek zostanie spełniony: albo aż tekst zawiera określony ciąg (`containsText`), albo aż tekst nie zawiera już określonego ciągu (`notContainsText`). Oba warunki można łączyć. Odpytywanie trwa do wygaśnięcia limitu czasu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Domyślnie | Opis |
|-----------|------|----------|---------|-------------|
| originalText | string | ✓ | — | Oryginalna treść tekstowa do porównania |
| selector | string | ✓ | — | Selektor docelowy do obserwacji tekstu |
| serial | string |  | — | Opcjonalny numer seryjny urządzenia |
| timeoutMs | number |  | `5000` | Maksymalny czas oczekiwania w milisekundach |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Należy podać co najmniej jeden z parametrów `containsText` lub `notContainsText`
- Oba warunki można łączyć — odpytywanie kończy się, gdy oba są spełnione
- Zwraca `matched: false` (z `success: true`), jeśli limit czasu wygaśnie bez dopasowania

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button",
  "originalText": "Loading"
}
```
<!-- TOOL_EXAMPLES_END -->
