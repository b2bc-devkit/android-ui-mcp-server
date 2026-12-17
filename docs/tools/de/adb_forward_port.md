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

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`, `remove` oder `list` |
| localPort | number | (add/remove) | TCP-Port auf der Host-Seite |
| remote | string | (add) | Geräteziel, z. B. `tcp:8080` oder `localabstract:my_socket` |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

```json
{ "action": "add", "localPort": 8080, "remote": "tcp:8080" }
```

```json
{ "action": "list" }
```

```json
{ "action": "remove", "localPort": 8080 }
```
