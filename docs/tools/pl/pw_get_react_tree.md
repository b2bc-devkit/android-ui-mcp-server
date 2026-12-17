# pw_get_react_tree

Pobierz drzewo komponentów React z połączonego WebView.

## Opis

Przechodzi drzewo React Fiber za pomocą wstrzykniętego silnika automatyzacji Playwright i zwraca reprezentację JSON hierarchii komponentów. Przydatne do inspekcji struktury komponentów React, propsów i stanu w hybrydowych lub opartych na React aplikacjach Android.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| maxDepth | number | | — | Maksymalna głębokość drzewa komponentów do przejścia |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach. Zwiększ dla dużych drzew lub wolnych WebView |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Uwagi

- Wymaga, aby aplikacja używała React w WebView
- Duże drzewa mogą wymagać więcej czasu na serializację — zwiększ `timeoutMs` odpowiednio
- Użyj `pw_select_react_component`, aby następnie współdziałać z konkretnym komponentem

## Przykłady

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 10, "timeoutMs": 60000 }
```
