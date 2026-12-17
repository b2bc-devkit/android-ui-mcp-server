# ui_clear_text

Text aus einem Eingabefeld anhand eines Selektors löschen (native UI oder WebView DOM).

## Beschreibung

Im **nativen Modus**: Löst das Feld anhand des Selektors auf, klickt es an, wählt den gesamten Text aus und löscht ihn. Wenn der Selektor nicht übereinstimmt, wird automatisch versucht, das aktuell fokussierte `EditText` als Fallback zu finden.

Im **WebView-Modus** (`webview: true`): Löscht Text im verbundenen WebView-DOM mit einem CSS-Selektor.

### Selektor-Formate (Nativer Modus)

| Format | Beispiel |
|--------|---------|
| Klartext (aktueller Feldwert) | `Hello World` |
| Resource ID | `@id:com.example:id/emailInput` |
| Klassenname | `@class:android.widget.EditText` |
| Content-Beschreibung | `@desc:Email address` |
| XPath | `//node[@text='...']` |

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor (siehe Formate oben). Für den WebView-Modus einen CSS-Selektor verwenden. |
| webview | boolean | | Wenn `true`, Text im verbundenen WebView-DOM mit CSS-Selektor löschen |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

```json
{ "selector": "@id:com.example:id/emailInput" }
```

```json
{ "selector": "#email-input", "webview": true }
```
