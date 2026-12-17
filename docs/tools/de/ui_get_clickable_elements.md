# ui_get_clickable_elements

Alle interaktiven (klickbaren/fokussierbaren) Elemente aus der aktuellen UI-Hierarchie abrufen.

## Beschreibung

Dumpet die aktuelle UI-Hierarchie und gibt nur Elemente zurück, die klickbar oder fokussierbar sind, mit ihren Text-Labels, Resource-IDs, Content-Beschreibungen und zentralen Tipp-Koordinaten.

Verwenden Sie dies, wenn Sie schnell alle interaktiven Elemente finden müssen, ohne den vollständigen UI-Baum zu parsen.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| includeFocusable | boolean | | true | Auch fokussierbare Elemente einbeziehen, die nicht explizit klickbar sind |
| packageName | string | | — | Nach Paketname filtern — nur Elemente aus diesem Paket zurückgeben |
| serial | string | | — | Seriennummer des Geräts (optional, verwendet das erste Gerät, falls weggelassen) |

## Beispiele

```json
{}
```

```json
{ "packageName": "com.example.app", "includeFocusable": false }
```
