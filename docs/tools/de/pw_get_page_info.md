# pw_get_page_info

Aktuelle URL und Titel der verbundenen WebView-Seite abrufen.

## Beschreibung

Ruft die URL und den Titel der aktuell geladenen WebView-Seite über den CDP-Befehl `Page.getNavigationHistory` ab. Im Gegensatz zu `pw_eval` ist dafür kein JavaScript-eval erforderlich — das Tool funktioniert auch, wenn eine Content-Security-Policy (CSP) `unsafe-eval` blockiert. Zusätzlich wird `cspBlocking` gemeldet, das anzeigt, ob die Seite eine CSP verwendet, die eval-basierte `pw_*`-Tools blockieren würde. Nützlich zur Erkennung der aktuellen URL in SPAs mit Hash- oder History-Routing sowie zur Diagnose von Timeouts bei `pw_*`-Tools.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect`)
- Funktioniert auch bei aktivierter CSP, die `unsafe-eval` blockiert
- Verwenden Sie dieses Tool zur Diagnose, wenn `pw_*`-Tools timeouten

## Beispiele

```json
{}
```
