# pw_dump_react_tree

Alias dla zrzutu drzewa Reacta z opcjonalnymi parametrami rootSelector/maxDepth/includeProps. Zwraca czytelne podsumowanie drzewa.

## Opis

Zrzuca drzewo komponentów Reacta jako czytelne podsumowanie tekstowe. Deleguje do `pw_get_react_tree` i renderuje wynik z opcjonalnymi propsami. Przydatne do zrozumienia hierarchii komponentów WebView opartego na React bez ręcznego badania fiberów.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string |  | Selektor CSS elementu głównego (opcjonalny — domyślnie body dokumentu) |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Użyj `maxDepth`, aby ograniczyć głębokość traversji dla dużych drzew
- Użyj `includeProps`, aby uwidocznić konkretne wartości propsów w wyniku

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
