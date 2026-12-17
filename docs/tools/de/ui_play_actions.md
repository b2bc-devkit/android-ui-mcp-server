# ui_play_actions

Eine zuvor aufgezeichnete Sequenz von UI-Aktionen abspielen.

## Beschreibung

Spielt eine Liste von UI-Aktionen (Klicks, Tipps, Wischgesten, Texteingaben, Tastendrücke, Wartezeiten) auf dem Gerät ab. Aktionen können direkt bereitgestellt oder aus einer zuvor gespeicherten Aufnahmesitzung geladen werden.

Aktionen werden in der Reihenfolge mit ihrem ursprünglichen Timing abgespielt (mit einem optionalen Geschwindigkeitsmultiplikator).

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| actions | array<object> | ✓ | Array von Aktionsobjekten zum Abspielen |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Aktionsformat

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "actions": [
    {
      "type": "click",
      "xpath": "//node[@text='Login']"
    }
  ]
}
```
<!-- TOOL_EXAMPLES_END -->
