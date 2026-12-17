# pw_press

Eine Tastaturtaste im Kontext eines ausgewählten Elements in der WebView drücken.

## Beschreibung

Lokalisiert das Element über die injizierte Playwright-Automatisierungs-Engine und drückt die angegebene Tastaturtaste. Nützlich zum Absenden von Formularen (Enter), Umschalten von Checkboxen (Space) oder Auslösen von Tastenkombinationen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| key | string | ✓ | Zu drückende Tastaturtaste (z. B. `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "key": "Enter"
}
```
<!-- TOOL_EXAMPLES_END -->
