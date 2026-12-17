# adb_forward_port

ADB-Portweiterleitung zwischen Host-Rechner und Android-Gerät verwalten.

## Beschreibung

Einen lokalen TCP-Port auf dem Host-Rechner an einen Port oder Abstract-Socket auf dem Gerät weiterleiten. Unterstützt auch Reverse-Weiterleitung (Gerät → Host) sowie das Auflisten oder Entfernen bestehender Weiterleitungen.

### Aktionen

| Aktion | Beschreibung |
|--------|-------------|
| `add` | `Host tcp:<localPort>` → `Gerät <remote>` weiterleiten |
| `remove` | Weiterleitungsregel für `localPort` entfernen |
| `list` | Alle aktiven Portweiterleitungen auflisten |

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
  "local": "tcp:8080",
  "remote": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
