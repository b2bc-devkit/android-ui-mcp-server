# ui_find_by_image

Ein UI-Element durch Übereinstimmung eines Template-Bildes auf dem Bildschirm finden.

## Beschreibung

Nimmt ein Template-Bild (entweder aus einem Dateipfad oder base64-kodiert) und sucht es auf dem aktuellen Gerätebildschirm mittels Template-Matching. Gibt die Bildschirmkoordinate(n) zurück, an denen das Template gefunden wurde.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| templateBase64 | string | ✓ | Base64-kodiertes Template-Bild |
| threshold | number |  | Übereinstimmungsschwelle (0–1). Höher = strengere Übereinstimmung |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Das Template-Bild sollte ein zugeschnittener Ausschnitt des Bildschirms in derselben Auflösung wie das Gerät sein.
- Niedrigere `threshold`-Werte ermöglichen eine nachsichtigere Übereinstimmung, können jedoch falsch positive Ergebnisse liefern.

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "templateBase64": "<base64-encoded-image>"
}
```
<!-- TOOL_EXAMPLES_END -->
