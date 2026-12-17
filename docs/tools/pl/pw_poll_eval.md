# pw_poll_eval

Uruchamia pw_eval wielokrotnie, aż warunek zatrzymania zostanie spełniony lub osiągnięto maxIterations.

## Opis

Wielokrotnie ewaluuje wyrażenie JavaScript w WebView, aż warunek zatrzymania zostanie spełniony lub osiągnięto `maxIterations`. Warunek zatrzymania to logiczne wyrażenie JavaScript ewaluowane z lokalną zmienną `result` z bieżącej iteracji. Przydatne do czekania na asynchroniczne zmiany stanu, których nie można zaobserwować za pomocą pojedynczego eval.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Domyślnie | Opis |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | Wyrażenie JavaScript wykonywane w każdej iteracji |
| intervalMs | number |  | `500` | Opóźnienie między iteracjami w milisekundach |
| serial | string |  | — | Opcjonalny numer seryjny urządzenia |
| timeoutMs | number |  | `5000` | Limit czasu RPC na iterację dla ewaluacji |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Wyrażenie `stopCondition` ma dostęp do lokalnej zmiennej `result` powiązanej z wartością bieżącej iteracji
- Użyj `returnAll: true`, aby przeanalizować pełną historię odpytywania

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "expression": "document.readyState"
}
```
<!-- TOOL_EXAMPLES_END -->
