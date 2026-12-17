# pw_dump_react_tree

React-Komponentenbaum mit optionalen rootSelector/maxDepth/includeProps ausgeben und als lesbare Baumzusammenfassung zurückgeben.

## Beschreibung

Alias für den React-Baum-Dump. Durchläuft die vom injizierten Skript erkannten React-Roots und erstellt eine hierarchische Textdarstellung des Komponentenbaums. Optional können ausgewählte Props in die Ausgabe aufgenommen werden. Nützlich, um die Struktur einer React-Anwendung in einer WebView zu inspizieren.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string |  | CSS-Selektor des Wurzelelements (optional — standardmäßig der Dokument-Body) |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- `rootSelector` ist derzeit rein informativ; die Traversierung beginnt immer bei den erkannten React-Roots
- Verwenden Sie `includeProps`, um spezifische Props in der Ausgabe anzuzeigen

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
