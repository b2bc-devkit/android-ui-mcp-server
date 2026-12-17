# ui_screenshot_element

Ein Screenshot eines bestimmten UI-Elements aufnehmen.

## Beschreibung

Erfasst nur den Bereich des Bildschirms, der von dem durch den angegebenen XPath-Selektor identifizierten UI-Element belegt ist. Gibt ein base64-kodiertes PNG des zugeschnittenen Elementbereichs zurück.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | XPath-Selektor zur Identifizierung des Elements |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

```json
{ "selector": "//node[@resource-id='com.example:id/profileImage']" }
```

```json
{ "selector": "//node[@text='Submit']" }
```
