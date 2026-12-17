# ui_click_by_text

Ein natives UI-Element durch Übereinstimmung mit seinem sichtbaren Text anklicken.

## Beschreibung

Durchsucht die aktuelle UI-Hierarchie nach einem Element, dessen Text oder Content-Beschreibung mit der angegebenen Zeichenfolge übereinstimmt, und klickt es an. Unterstützt exakte und teilweise Textübereinstimmung.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| text | string | ✓ | — | Zu übereinstimmender Text |
| exact | boolean | | true | Wenn `true`, muss der Text exakt übereinstimmen. Wenn `false`, wird teilweise Übereinstimmung verwendet. |
| includeContentDescription | boolean | | true | Auch in `contentDescription` / Accessibility-Label suchen |
| clickableOnly | boolean | | true | Nur Elemente berücksichtigen, die als klickbar markiert sind |
| serial | string | | — | Optionale Seriennummer des Geräts |

## Beispiele

Exakte Übereinstimmung:
```json
{ "text": "Sign In" }
```

Teilweise Übereinstimmung:
```json
{ "text": "Sign", "exact": false }
```
