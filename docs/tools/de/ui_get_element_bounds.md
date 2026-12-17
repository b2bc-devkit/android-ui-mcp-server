# ui_get_element_bounds

Die Bounding-Box und die Mittelpunktskoordinaten eines UI-Elements abrufen.

## Beschreibung

Durchsucht die UI-Hierarchie nach einem Element, das den angegebenen Kriterien entspricht, und gibt dessen Bildschirmgrenzen (`left`, `top`, `right`, `bottom`) und Mittelpunktskoordinaten (`centerX`, `centerY`) zurück.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| className | string | | Android-Klassenname, z. B. `android.widget.Button` |
| text | string | | Exakte Textübereinstimmung |
| resourceId | string | | Resource ID, z. B. `com.example:id/submit` |
| contentDesc | string | | Content-Beschreibung / Accessibility-Label |
| packageName | string | | Paketname-Filter |
| xpath | string | | Roher XPath, z. B. `//node[@text="OK"]` |
| serial | string | | Optionale Seriennummer des Geräts |

Mindestens ein Filterkriterium muss angegeben werden.

## Beispiele

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
