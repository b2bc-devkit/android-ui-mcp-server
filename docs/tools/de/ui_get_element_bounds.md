# ui_get_element_bounds

Die Bounding-Box und die Mittelpunktskoordinaten eines UI-Elements abrufen.

## Beschreibung

Durchsucht die UI-Hierarchie nach einem Element, das den angegebenen Kriterien entspricht, und gibt dessen Bildschirmgrenzen (`left`, `top`, `right`, `bottom`) und Mittelpunktskoordinaten (`centerX`, `centerY`) zurück.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| xpath | string | ✓ | Roher XPath, z. B. `//node[@text="OK"]` |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
