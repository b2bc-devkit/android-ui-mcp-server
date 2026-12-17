# pw_select_react_component

Eine React-Komponente in der WebView mit einem react=-Selektor auswählen.

## Beschreibung

Findet und wählt eine React-Komponente in der verbundenen WebView mit der Playwright `react=`-Selektor-Syntax. Gibt Informationen über die Komponenteninstanz, ihre Props und den DOM-Knoten zurück. Nützlich als erster Schritt vor der Interaktion mit React-spezifischen Elementen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-artiger Selektor |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Komponentennamen unterscheiden zwischen Groß- und Kleinschreibung
- Prop-Filter (`[prop=value]`) sind optional
- Verwenden Sie zuerst `pw_get_react_tree`, um Komponentennamen zu ermitteln

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
