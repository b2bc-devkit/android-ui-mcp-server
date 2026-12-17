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

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
