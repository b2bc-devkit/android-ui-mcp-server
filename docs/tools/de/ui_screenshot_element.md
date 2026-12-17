# ui_screenshot_element

Ein Screenshot eines bestimmten UI-Elements aufnehmen.

## Beschreibung

Erfasst nur den Bereich des Bildschirms, der von dem durch den angegebenen XPath-Selektor identifizierten UI-Element belegt ist. Gibt ein base64-kodiertes PNG des zugeschnittenen Elementbereichs zurück.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| xpath | string | ✓ | XPath-Selektor zur Identifizierung des Elements |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
