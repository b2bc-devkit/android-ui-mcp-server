# ui_webview

Mit WebView-Inhalten über das Chrome DevTools Protocol (CDP) interagieren.

## Beschreibung

Bietet eine Mehrbefehls-Schnittstelle zur Automatisierung von Webinhalten in Android-WebViews. Unterstützt das Verbinden mit einem bestimmten WebView anhand des Paketnamens, das Ausführen von JavaScript, das Abfragen von DOM-Elementen, die Navigation, das Aufnehmen von Screenshots und das Auslesen von Konsolenprotokollen.

Dieses Tool ermöglicht die Automatisierung von Webinhalten, die über den Standard-UIAutomator nicht zugänglich sind, einschließlich Hybrid-Apps, In-App-Browsern, React Native, Cordova und anderen webbasierten UI-Frameworks.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| command | string | ✓ | Einer von: `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog` |
| limit | number |  | Anzahl der letzten Protokollzeilen für `getConsoleLog` |
| packageName | string |  | Paketname für `connect`. Wenn weggelassen, wird automatisch das erste verfügbare WebView verbunden |
| script | string |  | JavaScript-Code für `evaluate` |
| selector | string |  | CSS-Selektor für `querySelector` / `click` |
| serial | string |  | Optionale Seriennummer des Geräts |
| text | string |  | Text für `type` / `findByText` |
| url | string |  | URL für `navigate` |
<!-- TOOL_PARAMETERS_END -->

## Befehle

| Befehl | Beschreibung |
|---------|-------------|
| `list` | Alle verfügbaren WebViews zum Debuggen auflisten |
| `connect` | Mit einem bestimmten WebView verbinden (anhand des Paketnamens) |
| `disconnect` | Vom aktuellen WebView trennen |
| `querySelector` | Element anhand eines CSS-Selektors finden |
| `click` | Element anhand eines CSS-Selektors anklicken |
| `type` | Text in das fokussierte Element eingeben |
| `evaluate` | JavaScript ausführen und Ergebnis zurückgeben |
| `getText` | Gesamten Textinhalt der Seite abrufen |
| `findByText` | Elemente finden, die einen bestimmten Text enthalten |
| `screenshot` | Screenshot des WebView-Inhalts aufnehmen |
| `getSource` | Vollständigen HTML-Quellcode der Seite abrufen |
| `navigate` | Zu einer URL navigieren |
| `getConsoleLog` | Erfasste Konsolenprotokoll-Einträge abrufen |
| `clearConsoleLog` | Den Konsolenprotokoll-Puffer leeren |

## Beispiele

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
