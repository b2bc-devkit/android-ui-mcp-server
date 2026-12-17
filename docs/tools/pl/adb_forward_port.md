# adb_forward_port

Zarządzaj przekierowaniem portów ADB między maszyną hosta a urządzeniem Android.

## Opis

Przekieruj lokalny port TCP na maszynie hosta do portu lub gniazda abstrakcyjnego na urządzeniu. Obsługuje również przekierowanie odwrotne (urządzenie → host) oraz wyświetlanie lub usuwanie istniejących przekierowań.

### Akcje

| Akcja | Opis |
|-------|------|
| `add` | Przekieruj `host tcp:<localPort>` → `device <remote>` |
| `remove` | Usuń regułę przekierowania dla `localPort` |
| `list` | Wyświetl wszystkie aktywne przekierowania portów |

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| local | string | ✓ | Specyfikacja lokalnego punktu końcowego, np. 'tcp:8080' |
| remote | string | ✓ | Cel urządzenia, np. `tcp:8080` lub `localabstract:my_socket` |
| serial | string | ✓ | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "serial": "emulator-5554",
  "local": "tcp:8080",
  "remote": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
