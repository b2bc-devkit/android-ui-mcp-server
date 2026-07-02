# pw_wait_for_text_change

Czeka, aż tekst elementu spełni warunki contains/notContains.

## Opis

Odpytuje treść tekstową elementu w WebView w konfigurowalnych odstępach czasu, aż warunek zostanie spełniony: albo aż tekst zawiera określony ciąg (`containsText`), albo aż tekst nie zawiera już określonego ciągu (`notContainsText`). Oba warunki można łączyć. Odpytywanie trwa do wygaśnięcia limitu czasu.

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| selector | string | | body | Selektor docelowy do obserwacji tekstu |
| containsText | string | | — | Czeka, aż tekst będzie zawierał ten ciąg |
| notContainsText | string | | — | Czeka, aż tekst nie będzie już zawierał tego ciągu |
| timeoutMs | number | yes | — | Maksymalny czas oczekiwania w milisekundach |
| pollIntervalMs | number | | 3000 | Interwał odpytywania w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Należy podać co najmniej jeden z parametrów `containsText` lub `notContainsText`
- Oba warunki można łączyć — odpytywanie kończy się, gdy oba są spełnione
- Zwraca `matched: false` (z `success: true`), jeśli limit czasu wygaśnie bez dopasowania

## Przykłady

```json
{
  "selector": ".status",
  "containsText": "Ready",
  "timeoutMs": 30000
}
```

```json
{
  "selector": "#modal",
  "notContainsText": "Loading",
  "timeoutMs": 60000,
  "pollIntervalMs": 1000
}
```
