# adb_get_permissions

Alle von einem Paket deklarierten und angeforderten Berechtigungen auflisten, einschließlich des Gewährungsstatus.

## Beschreibung

Gibt alle in der `AndroidManifest.xml` der App deklarierten Berechtigungen zurück, ob jede gewährt oder verweigert wurde, sowie den Berechtigungstyp (`dangerous`, `normal`, `signature` oder `unknown`).

Nützlich zur Fehlersuche bei berechtigungsbezogenen Problemen ohne das Lesen von Logcat-Rauschen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| package | string | ✓ | Paketname, z. B. `com.example.app` |
| serial | string |  | Seriennummer des Geräts (optional, verwendet das erste Gerät, falls weggelassen) |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
