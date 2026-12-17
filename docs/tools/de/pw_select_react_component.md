# pw_select_react_component

Eine React-Komponente in der WebView mit einem react=-Selektor auswählen.

## Beschreibung

Findet und wählt eine React-Komponente in der verbundenen WebView mit der Playwright `react=`-Selektor-Syntax. Gibt Informationen über die Komponenteninstanz, ihre Props und den DOM-Knoten zurück. Nützlich als erster Schritt vor der Interaktion mit React-spezifischen Elementen.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| query | string | ✓ | — | React-Selektor-Abfrage im Format `react=ComponentName[prop=value]` |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Komponentennamen unterscheiden zwischen Groß- und Kleinschreibung
- Prop-Filter (`[prop=value]`) sind optional
- Verwenden Sie zuerst `pw_get_react_tree`, um Komponentennamen zu ermitteln

## Beispiele

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
