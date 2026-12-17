# ui_play_actions

Eine zuvor aufgezeichnete Sequenz von UI-Aktionen abspielen.

## Beschreibung

Spielt eine Liste von UI-Aktionen (Klicks, Tipps, Wischgesten, Texteingaben, Tastendrücke, Wartezeiten) auf dem Gerät ab. Aktionen können direkt bereitgestellt oder aus einer zuvor gespeicherten Aufnahmesitzung geladen werden.

Aktionen werden in der Reihenfolge mit ihrem ursprünglichen Timing abgespielt (mit einem optionalen Geschwindigkeitsmultiplikator).

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| actions | array | (oder sessionId) | Array von Aktionsobjekten zum Abspielen |
| sessionId | string | (oder actions) | ID einer zuvor aufgezeichneten Sitzung zum Abspielen |
| speedMultiplier | number | | Wiedergabe-Geschwindigkeitsfaktor (z. B. `2` = 2× schneller, `0.5` = halbe Geschwindigkeit) |
| serial | string | | Optionale Seriennummer des Geräts |

## Aktionsformat

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Beispiele

```json
{
  "sessionId": "session-abc123",
  "speedMultiplier": 1.5
}
```
