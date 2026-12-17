# pw_find_interactive

Znajduje elementy interaktywne z opcjonalnymi metadanymi obsługi Reacta.

## Opis

Wyszukuje wszystkie elementy interaktywne (przyciski, pola wejściowe, linki, cele menu kontekstowego) w WebView, wyodrębnia ich ścieżkę CSS, prostokąt ograniczający i typy obsługi Reacta, a następnie filtruje według żądanej kategorii. Przydatne do odkrywania, co można kliknąć lub na czym ustawić fokus w WebView bez ręcznego badania DOM.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Zwraca metadane obsługi Reacta (np. `onClick`, `onMouseDown`), gdy są dostępne
- Użyj `filter`, aby zawęzić wyniki do konkretnego typu elementu

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
