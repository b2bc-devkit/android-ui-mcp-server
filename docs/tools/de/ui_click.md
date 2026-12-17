# ui_click

Auf ein UI-Element auf dem Android-Gerät klicken.

## Beschreibung

Klickt auf ein UI-Element, das durch einen XPath-Selektor identifiziert wird, oder tippt auf bestimmte Bildschirmkoordinaten. XPath-Selektoren werden anhand des aktuellen UIAutomator2-UI-Hierarchie-Dumps ausgewertet.

### Häufige XPath-Muster

| Muster | Beispiel |
|---------|---------|
| Nach Text | `//node[@text='Button Text']` |
| Nach Resource ID | `//node[@resource-id='com.example:id/submit']` |
| Nach Klasse | `//node[@class='android.widget.Button']` |
| Nach content-desc | `//node[@content-desc='Menu']` |
| Kombiniert | `//node[@class='android.widget.Button' and @text='OK']` |
| Enthält Text | `//node[contains(@text, 'Hello')]` |

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| x | number |  | X-Koordinate für direktes Tippen |
| xpath | string |  | XPath-Selektor zum Finden des Elements |
| y | number |  | Y-Koordinate für direktes Tippen |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
