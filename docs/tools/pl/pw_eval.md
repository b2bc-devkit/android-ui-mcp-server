# pw_eval

Ewaluuj wyrażenie JavaScript w kontekście połączonego WebView.

## Opis

Wykonuje JavaScript wewnątrz WebView za pomocą wstrzykniętego silnika automatyzacji Playwright. Wartości pojedynczego wyrażenia są przekazywane bezpośrednio. Kod wieloinstrukcyjny lub kod zawierający deklaracje zmiennych (`var`/`let`/`const`) lub instrukcje `return` jest automatycznie opakowywany w IIFE (`(function(){...})()`), chyba że wyrażenie już zaczyna się od jednego.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| expression | string | ✓ | — | Wyrażenie JavaScript do ewaluacji |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach. Zwiększ dla skryptów, które powoli generują wyniki |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Uwagi

- Wartość zwracana jest serializowana do JSON
- Użyj `pw_inject_script` dla bardziej złożonych skryptów wymagających `await` na najwyższym poziomie
- Automatyczne opakowywanie IIFE obsługuje większość przypadków wieloinstrukcyjnych automatycznie

## Przykłady

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
