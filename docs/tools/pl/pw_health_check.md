# pw_health_check

Sprawdza stan responsywności WebView i strony.

## Opis

Wykonuje lekką sondę zdrowia w WebView, która sprawdza stan załadowania strony, obecność Reacta, gotowość DOM, tytuł i adres URL. Mierzy czas odpowiedzi w obie strony. Przydatne do diagnozowania, czy WebView odpowiada przed uruchomieniem innych narzędzi `pw_*`.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Zwraca `pageLoaded`, `hasReact`, `domReady`, `title`, `url` oraz `lastResponseMs`
- Użyj do diagnozowania, dlaczego narzędzia `pw_*` przekraczają limit czasu

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
