# ui_scroll_to

Den Bildschirm oder einen scrollbaren Container scrollen, um ein Element in den sichtbaren Bereich zu bringen.

## Beschreibung

Scrollt in die angegebene Richtung, bis das Zielelement sichtbar ist, oder scrollt zu einem bestimmten, durch einen Selektor identifizierten Element. Unterstützt native scrollbare UI-Container.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | | XPath-Selektor des Zielelements, zu dem gescrollt werden soll |
| direction | string | | Scrollrichtung: `up`, `down`, `left`, `right` |
| scrollSteps | number | | Anzahl der Scroll-Schritte (Standard: 5) |
| containerSelector | string | | XPath des scrollbaren Containers (Standard: erste scrollbare Ansicht) |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

Nach unten scrollen, bis das Element sichtbar ist:
```json
{ "selector": "//node[@text='Footer']", "direction": "down" }
```

In einer horizontalen Liste nach links scrollen:
```json
{ "direction": "left", "scrollSteps": 3 }
```
