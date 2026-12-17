# pw_wait_for_react_update

Czekaj na aktualizację React Fiber w połączonym WebView.

## Opis

Nasłuchuje zdarzeń commit React Fiber za pomocą wstrzykniętego silnika automatyzacji. Rozwiązuje się po zakończeniu cyklu aktualizacji stanu/propsów React. Przydatne do synchronizacji automatyzacji z asynchronicznymi zmianami stanu React.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| timeout | number | | — | Maksymalny czas w milisekundach na oczekiwanie na aktualizację React Fiber (po stronie Playwright) |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach. Powinien być większy niż `timeout` |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Uwagi

- `timeoutMs` powinien zawsze być większy niż `timeout`, aby uniknąć przekroczenia czasu CDP przed przekroczeniem czasu Playwright
- Przydatne po wyzwoleniu akcji powodujących asynchroniczne zmiany stanu React (np. kliknięcia przycisków, wywołania API)

## Przykłady

```json
{ "timeout": 5000, "timeoutMs": 10000 }
```
