# pw_dump_react_tree

React-Komponentenbaum mit optionalen rootSelector/maxDepth/includeProps ausgeben und als lesbare Baumzusammenfassung zurückgeben.

## Beschreibung

Alias für den React-Baum-Dump. Durchläuft die vom injizierten Skript erkannten React-Roots und erstellt eine hierarchische Textdarstellung des Komponentenbaums. Optional können ausgewählte Props in die Ausgabe aufgenommen werden. Nützlich, um die Struktur einer React-Anwendung in einer WebView zu inspizieren.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| rootSelector | string | | — | Optionaler Root-Selektor (derzeit rein informativ; die Traversierung beginnt bei den erkannten React-Roots) |
| maxDepth | number | | 10 | Maximale Tiefe der Traversierung |
| includeProps | string[] | | — | Optionale Liste von Prop-Namen, die in die Textausgabe aufgenommen werden |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- `rootSelector` ist derzeit rein informativ; die Traversierung beginnt immer bei den erkannten React-Roots
- Verwenden Sie `includeProps`, um spezifische Props in der Ausgabe anzuzeigen

## Beispiele

```json
{ "maxDepth": 5 }
```

```json
{ "includeProps": ["title", "onClick"], "maxDepth": 8 }
```
