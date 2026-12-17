# ui_click_by_text

Ein natives UI-Element durch Übereinstimmung mit seinem sichtbaren Text anklicken.

## Beschreibung

Durchsucht die aktuelle UI-Hierarchie nach einem Element, dessen Text oder Content-Beschreibung mit der angegebenen Zeichenfolge übereinstimmt, und klickt es an. Unterstützt exakte und teilweise Textübereinstimmung.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| text | string | ✓ | Zu übereinstimmender Text |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
