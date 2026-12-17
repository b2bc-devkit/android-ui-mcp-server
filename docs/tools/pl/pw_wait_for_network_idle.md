# pw_wait_for_network_idle

Czekaj, aż WebView nie będzie mieć oczekujących żądań XHR lub fetch.

## Opis

Monitoruje aktywne żądania sieciowe z połączonego WebView i rozwiązuje się, gdy nie ma oczekujących żądań XHR lub fetch przez określony czas bezczynności. Przydatne do czekania po nawigacji strony lub akcjach wyzwalających aktywność sieciową.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| timeout | number | | 10000 | Maksymalny czas oczekiwania w milisekundach |
| idleTime | number | | 500 | Minimalny czas bez oczekujących żądań, aby uznać sieć za bezczynną (ms) |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Uwagi

- Monitoruje tylko XHR i fetch — nie śledzi WebSockets ani innych protokołów
- Użyj po nawigacji lub naciśnięciu przycisków wyzwalających wywołania API
- Zwiększ `timeout` dla wolnych warunków sieciowych

## Przykłady

```json
{}
```

```json
{ "timeout": 15000, "idleTime": 1000 }
```
