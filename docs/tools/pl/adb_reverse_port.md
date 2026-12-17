# adb_reverse_port

Zarządzaj odwrotnym przekierowaniem portów ADB z urządzenia do maszyny hosta.

## Opis

Odwrócone przekierowanie portu na urządzeniu Android do portu na maszynie hosta. Pozwala to aplikacjom uruchomionym na urządzeniu łączyć się z usługami działającymi na maszynie deweloperskiej (np. lokalnym serwerem API).

### Akcje

| Akcja | Opis |
|-------|------|
| `add` | Przekieruj `device tcp:<remotePort>` → `host tcp:<localPort>` |
| `remove` | Usuń regułę odwrotnego przekierowania |
| `list` | Wyświetl wszystkie aktywne odwrotne przekierowania |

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
  "remote": "tcp:8080",
  "local": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
