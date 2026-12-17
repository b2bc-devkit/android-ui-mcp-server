# ui_scroll_to

Den Bildschirm oder einen scrollbaren Container scrollen, um ein Element in den sichtbaren Bereich zu bringen.

## Beschreibung

Scrollt in die angegebene Richtung, bis das Zielelement sichtbar ist, oder scrollt zu einem bestimmten, durch einen Selektor identifizierten Element. Unterstützt native scrollbare UI-Container.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| xpath | string | ✓ | XPath-Selektor des Zielelements, zu dem gescrollt werden soll |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
