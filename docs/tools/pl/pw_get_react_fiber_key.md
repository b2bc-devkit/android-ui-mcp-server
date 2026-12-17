# pw_get_react_fiber_key

Automatycznie wykrywa prefiks wewnętrznego klucza fiber Reacta używany w bieżącym WebView.

## Opis

React dołącza wewnętrzne właściwości takie jak `__reactProps$<key>` i `__reactFiber$<key>` do elementów DOM, gdzie `<key>` to losowy ciąg znaków zmieniający się przy każdej przebudowie/reinstalacji aplikacji. To narzędzie bada pierwsze dziecko `#root` (lub `document.body`) i zwraca:
- `keys`: wszystkie klucze wewnętrznych właściwości Reacta znalezione na elemencie
- `fiberKeyPrefix`: współdzielony losowy sufiks (np. `abc123def`), którego można użyć z `pw_eval`

Jedno wywołanie zastępuje ręczny wzorzec wykrywania `pw_eval`.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor w stylu Playwright |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Prefiks klucza fiber zmienia się przy każdej przebudowie/reinstalacji aplikacji — uruchom ponownie po reinstalacji aplikacji docelowej
- Użyj zwróconego `fiberKeyPrefix` z `pw_eval`, aby uzyskać dostęp do wewnętrznych struktur Reacta

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
