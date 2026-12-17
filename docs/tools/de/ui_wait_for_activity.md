# ui_wait_for_activity

Warten, bis eine bestimmte Android-Activity zur Vordergrund-Activity wird.

## Beschreibung

Fragt die Vordergrund-Activity in regelmäßigen Abständen ab, bis sie mit dem erwarteten Activity-Namen übereinstimmt oder das Timeout erreicht ist. Nützlich, um nach einem Navigationsereignis zu warten, bevor mit dem neuen Bildschirm interagiert wird.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| activity | string | ✓ | Activity-Name, auf den gewartet werden soll, z. B. `com.example.app/.MainActivity` oder nur `.MainActivity` |
| serial | string |  | Optionale Seriennummer des Geräts |
| timeoutMs | number |  | Maximale Wartezeit in Millisekunden |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
