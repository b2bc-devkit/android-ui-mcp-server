# pw_wait_for_react_update

Czekaj na aktualizację React Fiber w połączonym WebView.

## Opis

Nasłuchuje zdarzeń commit React Fiber za pomocą wstrzykniętego silnika automatyzacji. Rozwiązuje się po zakończeniu cyklu aktualizacji stanu/propsów React. Przydatne do synchronizacji automatyzacji z asynchronicznymi zmianami stanu React.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Domyślnie | Opis |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Selektor docelowy do obserwacji tekstu |
| serial | string |  | — | Opcjonalny numer seryjny urządzenia |
| timeoutMs | number |  | `5000` | Limit czasu CDP RPC w milisekundach. Powinien być większy niż `timeout` |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- `timeoutMs` powinien zawsze być większy niż `timeout`, aby uniknąć przekroczenia czasu CDP przed przekroczeniem czasu Playwright
- Przydatne po wyzwoleniu akcji powodujących asynchroniczne zmiany stanu React (np. kliknięcia przycisków, wywołania API)

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
