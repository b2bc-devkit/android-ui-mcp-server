# ui_input_text

Wpisz tekst w aktualnie aktywnym lub zaznaczonym polu wprowadzania.

## Opis

Wysyła wprowadzany tekst do urządzenia. Może wskazać konkretny element za pomocą selektora lub wpisać tekst w aktualnie aktywnym polu, jeśli nie podano selektora.

Obsługuje natywne wprowadzanie Android oraz wprowadzanie w DOM WebView. W trybie WebView ustawia atrybut value i wywołuje zdarzenia input/change.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| text | string | ✓ | Tekst do wpisania |
| selector | string | | Selektor XPath (natywny) lub selektor CSS (WebView) do uaktywnienia przed wpisaniem |
| webview | boolean | | Jeśli `true`, wpisz w elemencie DOM WebView |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

Wpisz w aktywnym polu:
```json
{ "text": "hello@example.com" }
```

Wskazanie konkretnego elementu:
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

Wpisywanie w WebView:
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
