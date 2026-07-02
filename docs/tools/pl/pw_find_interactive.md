# pw_find_interactive

Znajduje elementy interaktywne z opcjonalnymi metadanymi obsługi Reacta.

## Opis

Wyszukuje wszystkie elementy interaktywne (przyciski, pola wejściowe, linki, cele menu kontekstowego) w WebView, wyodrębnia ich ścieżkę CSS, prostokąt ograniczający i typy obsługi Reacta, a następnie filtruje według żądanej kategorii. Przydatne do odkrywania, co można kliknąć lub na czym ustawić fokus w WebView bez ręcznego badania DOM.

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| filter | string | | all | Filtr typu elementu interaktywnego: `buttons`, `inputs`, `links`, `context-menu-targets` lub `all` |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Zwraca metadane obsługi Reacta (np. `onClick`, `onMouseDown`), gdy są dostępne
- Użyj `filter`, aby zawęzić wyniki do konkretnego typu elementu

## Przykłady

```json
{ "filter": "buttons" }
```

```json
{ "filter": "all", "packageName": "com.example.app" }
```
