# ui_swipe

Eine Wischgeste auf dem Bildschirm des Android-Geräts ausführen.

## Beschreibung

Simuliert eine Wischgeste von einer Koordinate zu einer anderen. Kann für Scrollen, Wischen von Karten, Verwerfen von Benachrichtigungen und andere gestenbasierte Interaktionen verwendet werden.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| startX | number | ✓ | X-Startkoordinate in Pixeln |
| startY | number | ✓ | Y-Startkoordinate in Pixeln |
| endX | number | ✓ | X-Endkoordinate in Pixeln |
| endY | number | ✓ | Y-Endkoordinate in Pixeln |
| duration | number | | Wischdauer in Millisekunden (Standard: 300) |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

Nach oben wischen (nach unten scrollen):
```json
{ "startX": 540, "startY": 1400, "endX": 540, "endY": 400 }
```

Nach rechts wischen (zurück gehen):
```json
{ "startX": 50, "startY": 960, "endX": 900, "endY": 960, "duration": 200 }
```
