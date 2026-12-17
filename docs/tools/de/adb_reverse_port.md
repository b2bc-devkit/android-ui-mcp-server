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

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`, `remove` oder `list` |
| remotePort | number | (add/remove) | TCP-Port auf der Geräte-Seite |
| localPort | number | (add) | TCP-Port auf der Host-Seite, an den weitergeleitet wird |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

```json
{ "action": "add", "remotePort": 3000, "localPort": 3000 }
```

```json
{ "action": "list" }
```
