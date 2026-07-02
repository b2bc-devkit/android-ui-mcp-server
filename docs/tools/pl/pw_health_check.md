# pw_health_check

Sprawdza stan responsywności WebView i strony.

## Opis

Wykonuje lekką sondę zdrowia w WebView, która sprawdza stan załadowania strony, obecność Reacta, gotowość DOM, tytuł i adres URL. Mierzy czas odpowiedzi w obie strony. Przydatne do diagnozowania, czy WebView odpowiada przed uruchomieniem innych narzędzi `pw_*`.

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |
| timeoutMs | number | | 30000 | Limit czasu RPC w milisekundach |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Zwraca `pageLoaded`, `hasReact`, `domReady`, `title`, `url` oraz `lastResponseMs`
- Użyj do diagnozowania, dlaczego narzędzia `pw_*` przekraczają limit czasu

## Przykłady

```json
{}
```

```json
{ "packageName": "com.example.app" }
```
