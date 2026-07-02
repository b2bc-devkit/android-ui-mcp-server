# ui_rotate

Den Bildschirm des Geräts drehen.

## Beschreibung

Setzt die Bildschirmausrichtung auf Hochformat, Querformat oder automatischen Rotationsmodus.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| orientation | string | ✓ | `portrait`, `landscape`, `portrait_reverse`, `landscape_reverse` oder `auto` |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
