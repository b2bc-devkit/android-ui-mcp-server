# pw_poll_eval

Uruchamia pw_eval wielokrotnie, aż warunek zatrzymania zostanie spełniony lub osiągnięto maxIterations.

## Opis

Wielokrotnie ewaluuje wyrażenie JavaScript w WebView, aż warunek zatrzymania zostanie spełniony lub osiągnięto `maxIterations`. Warunek zatrzymania to logiczne wyrażenie JavaScript ewaluowane z lokalną zmienną `result` z bieżącej iteracji. Przydatne do czekania na asynchroniczne zmiany stanu, których nie można zaobserwować za pomocą pojedynczego eval.

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| expression | string | yes | — | Wyrażenie JavaScript wykonywane w każdej iteracji |
| stopCondition | string | yes | — | Logiczne wyrażenie JavaScript ewaluowane z lokalną zmienną `result` z bieżącej iteracji |
| maxIterations | number | yes | — | Maksymalna liczba iteracji odpytywania |
| intervalMs | number | yes | — | Opóźnienie między iteracjami w milisekundach |
| returnAll | boolean | | false | Gdy true, zwraca wszystkie wyniki iteracji; w przeciwnym razie tylko ostatni |
| timeoutMs | number | | 30000 | Limit czasu RPC na iterację dla ewaluacji |
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Wyrażenie `stopCondition` ma dostęp do lokalnej zmiennej `result` powiązanej z wartością bieżącej iteracji
- Użyj `returnAll: true`, aby przeanalizować pełną historię odpytywania

## Przykłady

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
