# ui_wait_for_activity

Warten, bis eine bestimmte Android-Activity zur Vordergrund-Activity wird.

## Beschreibung

Fragt die Vordergrund-Activity in regelmäßigen Abständen ab, bis sie mit dem erwarteten Activity-Namen übereinstimmt oder das Timeout erreicht ist. Nützlich, um nach einem Navigationsereignis zu warten, bevor mit dem neuen Bildschirm interagiert wird.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| activity | string | ✓ | — | Activity-Name, auf den gewartet werden soll, z. B. `com.example.app/.MainActivity` oder nur `.MainActivity` |
| timeout | number | | 10000 | Maximale Wartezeit in Millisekunden |
| interval | number | | 500 | Abfrageintervall in Millisekunden |
| serial | string | | — | Optionale Seriennummer des Geräts |

## Beispiele

```json
{
  "activity": "com.example.app/.DashboardActivity",
  "timeout": 15000
}
```
