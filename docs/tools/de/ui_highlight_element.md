# ui_highlight_element

Ein UI-Element auf dem Gerätebildschirm visuell hervorheben.

## Beschreibung

Zeichnet ein farbiges Overlay oder einen Rahmen auf ein UI-Element, das durch XPath identifiziert wird. Nützlich für Screenshot-Fehlersuche — machen Sie nach dem Hervorheben einen Screenshot, um visuell zu bestätigen, welches Element anvisiert wurde.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| xpath | string | ✓ | XPath-Selektor, der das hervorzuhebende Element identifiziert |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
