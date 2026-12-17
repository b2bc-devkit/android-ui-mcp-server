# pw_wait_for_network_idle

Czekaj, aż WebView nie będzie mieć oczekujących żądań XHR lub fetch.

## Opis

Monitoruje aktywne żądania sieciowe z połączonego WebView i rozwiązuje się, gdy nie ma oczekujących żądań XHR lub fetch przez określony czas bezczynności. Przydatne do czekania po nawigacji strony lub akcjach wyzwalających aktywność sieciową.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Domyślnie | Opis |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Opcjonalny numer seryjny urządzenia |
| timeoutMs | number |  | `5000` | Maksymalny czas oczekiwania w milisekundach |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Monitoruje tylko XHR i fetch — nie śledzi WebSockets ani innych protokołów
- Użyj po nawigacji lub naciśnięciu przycisków wyzwalających wywołania API
- Zwiększ `timeout` dla wolnych warunków sieciowych

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
