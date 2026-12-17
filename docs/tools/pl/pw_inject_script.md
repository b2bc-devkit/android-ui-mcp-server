# pw_inject_script

Wstrzyknij i wykonaj JavaScript w połączonym WebView przez Chrome DevTools Protocol.

## Opis

Wykonuje dowolny kod JavaScript w kontekście strony WebView używając `Runtime.evaluate` CDP. Obsługuje `await` dla operacji asynchronicznych. W przeciwieństwie do `pw_eval`, skrypt jest wykonywany bezpośrednio bez opakowywania w IIFE, dając pełną kontrolę nad kontekstem wykonania.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| script | string | ✓ | — | Kod JavaScript do wykonania. Może używać `await` |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView, gdy obecnych jest wiele WebView |

## Uwagi

- Skrypt działa w kontekście strony WebView z dostępem do `window`, `document`, itp.
- Obsługuje `await` na najwyższym poziomie (CDP obsługuje ewaluację asynchroniczną)
- Wartość zwracana jest serializowana i zwracana jako wynik

## Przykłady

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
