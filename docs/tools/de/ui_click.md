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

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | (oder x/y) | XPath-Selektor zum Finden des Elements |
| x | number | (oder selector) | X-Koordinate für direktes Tippen |
| y | number | (oder selector) | Y-Koordinate für direktes Tippen |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

```json
{ "selector": "//node[@text='Login']" }
```

```json
{ "x": 540, "y": 960 }
```
