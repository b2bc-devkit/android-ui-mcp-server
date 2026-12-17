# ui_input_text

Text in das aktuell fokussierte oder ausgewählte Eingabefeld eingeben.

## Beschreibung

Sendet Texteingabe an das Gerät. Kann ein bestimmtes Element über einen Selektor anvisieren oder in das aktuell fokussierte Feld eingeben, wenn kein Selektor angegeben ist.

Unterstützt native Android-Eingabe und WebView-DOM-Eingabe. Im WebView-Modus wird das value-Attribut gesetzt und input/change-Ereignisse ausgelöst.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| text | string | ✓ | Eingzugebender Text |
| selector | string | | XPath-Selektor (nativ) oder CSS-Selektor (WebView), der vor der Eingabe fokussiert werden soll |
| webview | boolean | | Wenn `true`, in ein WebView-DOM-Element eingeben |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

In fokussiertes Feld eingeben:
```json
{ "text": "hello@example.com" }
```

Ein bestimmtes Element anvisieren:
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

In WebView eingeben:
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
