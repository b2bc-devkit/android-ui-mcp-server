# pw_health_check

Reaktionsfähigkeit und Zustand der WebView-Seite überprüfen.

## Beschreibung

Führt einen Health-Check der verbundenen WebView durch und prüft, ob die Seite geladen ist, ob React vorhanden ist und ob das DOM bereit ist. Gibt zusätzlich den Seitentitel, die URL und die Antwortzeit in Millisekunden zurück. Nützlich, um zu verifizieren, dass die WebView-Verbindung funktioniert und die Seite interaktiv ist.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Gibt `success: false` zurück, wenn die Seite nicht reagiert
- `hasReact` erkennt React DevTools oder React-Root-Elemente

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
