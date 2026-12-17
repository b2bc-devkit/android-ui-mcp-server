# pw_select_react_component

Wybierz komponent React w WebView używając selektora react=.

## Opis

Znajduje i wybiera komponent React w połączonym WebView używając składni selektora `react=` Playwright. Zwraca informacje o instancji komponentu, jego propsach i węźle DOM. Przydatne jako pierwszy krok przed współdziałaniem z elementami specyficznymi dla React.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| query | string | ✓ | — | Zapytanie selektora React w formacie `react=ComponentName[prop=value]` |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu dla jawnego wyboru WebView |

## Uwagi

- Nazwy komponentów rozróżniają wielkość liter
- Filtry propsów (`[prop=value]`) są opcjonalne
- Użyj najpierw `pw_get_react_tree`, aby odkryć nazwy komponentów

## Przykłady

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
