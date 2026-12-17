# ui_press_key

Ein Tastenereignis an das Android-Gerät senden.

## Beschreibung

Sendet ein `KEYCODE_*`-Ereignis über `adb shell input keyevent`. Unterstützt benannte Tasten (z. B. `home`, `back`, `enter`, `volume_up`) und direkte numerische Tastencodes.

### Häufige Tastennamen

| Taste | Beschreibung |
|-----|-------------|
| `home` | Home-Taste (KEYCODE_HOME) |
| `back` | Zurück-Taste (KEYCODE_BACK) |
| `enter` | Enter-Taste |
| `space` | Leertaste |
| `delete` / `backspace` | Löschen/Rücktaste |
| `volume_up` / `volume_down` | Lautstärketasten |
| `power` | Power-Taste |
| `dpad_up/down/left/right` | D-Pad-Navigation |
| `copy` / `paste` / `cut` | Zwischenablage-Kürzel |
| `screenshot` | Screenshot-Taste |
| `app_switch` | Letzte-Apps-Taste |
| `escape` | Escape-Taste |

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| keycode | string | ✓ | Tastenname (siehe Tabelle) oder ein numerischer Android-Tastencode |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
