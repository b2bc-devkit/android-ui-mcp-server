# pw_dump_react_tree

Alias dla zrzutu drzewa Reacta z opcjonalnymi parametrami rootSelector/maxDepth/includeProps. Zwraca czytelne podsumowanie drzewa.

## Opis

Zrzuca drzewo komponentów Reacta jako czytelne podsumowanie tekstowe. Deleguje do `pw_get_react_tree` i renderuje wynik z opcjonalnymi propsami. Przydatne do zrozumienia hierarchii komponentów WebView opartego na React bez ręcznego badania fiberów.

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| rootSelector | string | | — | Opcjonalny selektor główny (obecnie informacyjny; traversja zaczyna się od wykrytych korzeni Reacta) |
| maxDepth | number | | 10 | Maksymalna głębokość traversji |
| includeProps | string[] | | — | Opcjonalna lista nazw propsów do uwzględnienia w wyniku tekstowym |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Użyj `maxDepth`, aby ograniczyć głębokość traversji dla dużych drzew
- Użyj `includeProps`, aby uwidocznić konkretne wartości propsów w wyniku

## Przykłady

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 20, "includeProps": ["onClick", "disabled"] }
```
