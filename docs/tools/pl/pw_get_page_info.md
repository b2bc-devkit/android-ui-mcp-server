# pw_get_page_info

Pobiera aktualny adres URL i tytuł połączonej strony WebView.

## Opis

W przeciwieństwie do `pw_eval`, to narzędzie NIE wymaga JavaScript eval i działa nawet wtedy, gdy Content-Security-Policy (CSP) blokuje `unsafe-eval`. Wykorzystuje polecenie CDP `Page.getNavigationHistory`, które jest uprzywilejowanym wywołaniem DevTools. Zwraca również `cspBlocking`, które wskazuje, czy strona używa CSP, które uniemożliwiłoby działanie narzędziom `pw_*` opartym na eval.

Przydatne do:
- Wykrywania aktualnego adresu URL w SPA (aplikacji jednostronicowej) używającej routingu opartego na hash lub historii
- Pobierania tytułu strony bez wykonywania JavaScript
- Diagnozowania, dlaczego narzędzia `pw_*` przekraczają limit czasu (blokowanie CSP)

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Nie wykonuje JavaScript — działa nawet przy rygorystycznym CSP
- Zwraca `url`, `title` oraz `cspBlocking`

## Przykłady

```json
{}
```
