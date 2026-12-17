# adb_run_as_shell

Einen Shell-Befehl auf dem Gerät mit Android `run-as` (Application-UID-Kontext) ausführen.

## Beschreibung

Führt einen Shell-Befehl so aus, als ob er von der App selbst in ihrem eigenen UID-Kontext ausgeführt worden wäre. Dies ist nützlich zum Lesen app-privater Dateien, für den Zugriff auf den internen Speicher der App oder zum Ausführen von mit der App gebündelten Binaries.

> **Hinweis**: `run-as` funktioniert nur für debuggbare Apps. Release-Builds oder System-Apps können dies ablehnen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| command | string | ✓ | Shell-Befehl, der im run-as-Kontext ausgeführt werden soll |
| package | string | ✓ | Android-Paketname, unter dem ausgeführt werden soll, z. B. `com.example.myapp` |
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "command": "ls files"
}
```
<!-- TOOL_EXAMPLES_END -->
