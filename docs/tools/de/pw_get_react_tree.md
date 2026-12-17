# pw_get_react_tree

Den React-Komponentenbaum aus der verbundenen WebView abrufen.

## Beschreibung

Durchläuft den React-Fiber-Baum über die injizierte Playwright-Automatisierungs-Engine und gibt eine JSON-Repräsentation der Komponentenhierarchie zurück. Nützlich zum Inspizieren der React-Komponentenstruktur, Props und State in hybriden oder React-basierten Android-Apps.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| maxDepth | number | | — | Maximale Tiefe des Komponentenbaums zum Durchlaufen |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden. Erhöhen für große Bäume oder langsame WebViews |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert, dass die App React in der WebView verwendet
- Große Bäume können länger zum Serialisieren dauern — `timeoutMs` entsprechend erhöhen
- Verwenden Sie `pw_select_react_component`, um dann mit einer bestimmten Komponente zu interagieren

## Beispiele

```json
{ "maxDepth": 5 }
```

```json
{ "maxDepth": 10, "timeoutMs": 60000 }
```
