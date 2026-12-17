# ui_find_by_image

Ein UI-Element durch Übereinstimmung eines Template-Bildes auf dem Bildschirm finden.

## Beschreibung

Nimmt ein Template-Bild (entweder aus einem Dateipfad oder base64-kodiert) und sucht es auf dem aktuellen Gerätebildschirm mittels Template-Matching. Gibt die Bildschirmkoordinate(n) zurück, an denen das Template gefunden wurde.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| templatePath | string | (oder base64) | — | Pfad zur Template-Bilddatei |
| templateBase64 | string | (oder path) | — | Base64-kodiertes Template-Bild |
| threshold | number | | 0.8 | Übereinstimmungsschwelle (0–1). Höher = strengere Übereinstimmung |
| returnAll | boolean | | false | Alle Übereinstimmungen über dem Schwellenwert zurückgeben. Standardmäßig wird nur die beste Übereinstimmung zurückgegeben. |
| serial | string | | — | Optionale Seriennummer des Geräts |

## Hinweise

- Das Template-Bild sollte ein zugeschnittener Ausschnitt des Bildschirms in derselben Auflösung wie das Gerät sein.
- Niedrigere `threshold`-Werte ermöglichen eine nachsichtigere Übereinstimmung, können jedoch falsch positive Ergebnisse liefern.

## Beispiele

```json
{
  "templatePath": "/path/to/button_template.png",
  "threshold": 0.9
}
```

```json
{
  "templateBase64": "<base64 string>",
  "returnAll": true,
  "threshold": 0.75
}
```
