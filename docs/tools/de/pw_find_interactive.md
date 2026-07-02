# pw_find_interactive

Interaktive Elemente in einer WebView finden, optional mit React-Handler-Metadaten.

## Beschreibung

Durchsucht das DOM nach interaktiven Elementen (Buttons, Inputs, Links, etc.) und gibt deren Tag, Text, CSS-Pfad, Bounding-Rect und erkannte React-Handler-Typen zurück. Die Ergebnisse können nach Elementtyp gefiltert werden. Probiert React-Props aus, um festzustellen, ob Handler wie `onClick`, `onContextMenu`, `onChange` usw. vorhanden sind.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| filter | string | | all | Filter für interaktive Elementtypen. Werte: `buttons`, `inputs`, `links`, `context-menu-targets`, `all` |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Es werden maximal 300 Elemente zurückgegeben
- Der Filter `context-menu-targets` gibt nur Elemente mit `onContextMenu`-Handler zurück

## Beispiele

```json
{ "filter": "buttons" }
```

```json
{ "filter": "inputs", "timeoutMs": 60000 }
```
