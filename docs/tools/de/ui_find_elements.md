# ui_find_elements

Alle UI-Elemente finden, die bestimmten Kriterien in der aktuellen Ansichtshierarchie entsprechen.

## Beschreibung

Durchsucht die UIAutomator2-UI-Hierarchie (oder das WebView-DOM) nach Elementen, die einem oder mehreren Kriterien entsprechen. Unterstützt XPath, Klassenname, Text, Resource ID, Content-Beschreibung, Paketname und Klickbarkeits-Filter.

Wenn `webview: true`, wird das verbundene WebView-DOM mit einem CSS-Selektor abgefragt.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts (nur nativer UI-Modus) |
| xpath | string | ✓ | Rohe XPath-Ausdruck. Elemente sind `<node>`-Tags: `//node[@class="..."]` |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
