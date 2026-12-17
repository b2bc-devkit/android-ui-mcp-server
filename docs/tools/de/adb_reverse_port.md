# adb_reverse_port

ADB-Reverse-Portweiterleitung vom Gerät zum Host-Rechner verwalten.

## Beschreibung

Leitet einen Port auf dem Android-Gerät an einen Port auf dem Host-Rechner weiter (Reverse-Weiterleitung). Dies ermöglicht Apps auf dem Gerät, Verbindungen zu Diensten auf dem Entwicklungsrechner herzustellen (z. B. einen lokalen API-Server).

### Aktionen

| Aktion | Beschreibung |
|--------|-------------|
| `add` | `Gerät tcp:<remotePort>` → `Host tcp:<localPort>` weiterleiten |
| `remove` | Eine Reverse-Weiterleitungsregel entfernen |
| `list` | Alle aktiven Reverse-Weiterleitungen auflisten |

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| local | string | ✓ | Lokale Endpunkt-Angabe, z. B. 'tcp:8080' |
| remote | string | ✓ | Geräteziel, z. B. `tcp:8080` oder `localabstract:my_socket` |
| serial | string | ✓ | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "serial": "emulator-5554",
  "remote": "tcp:8080",
  "local": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
