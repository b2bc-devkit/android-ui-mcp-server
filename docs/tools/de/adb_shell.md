# adb_shell

Einen Shell-Befehl auf dem verbundenen Android-Gerät ausführen.

## Beschreibung

Führt einen beliebigen Shell-Befehl über `adb shell` aus und gibt dessen Ausgabe zurück. Kann zum Abfragen des Gerätezustands, Verwalten von Paketen, Inspizieren des Dateisystems und mehr verwendet werden.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| command | string | ✓ | Der auszuführende Shell-Befehl |
| runAs | string |  | Optionaler Paketname zur Ausführung des Befehls im `run-as <package>`-Kontext |
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |
| timeoutMs | number |  | Optionale Zeitlimit-Angabe in Millisekunden |
<!-- TOOL_PARAMETERS_END -->

## Häufige Befehle

| Befehl | Beschreibung |
|---------|-------------|
| `pm list packages` | Alle installierten Pakete auflisten |
| `pm list packages -3` | Nur Drittanbieter-Pakete auflisten |
| `dumpsys battery` | Batteriezustand |
| `getprop ro.build.version.release` | Android-Version |
| `settings get global airplane_mode_on` | Eine globale Einstellung abrufen |
| `input keyevent 26` | Power-Taste drücken |

## Beispiele

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
