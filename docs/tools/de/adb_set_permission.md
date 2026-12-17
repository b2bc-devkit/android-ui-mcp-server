# adb_set_permission

Eine Android-Runtime-Berechtigung für eine installierte App gewähren oder entziehen.

## Beschreibung

Verwendet intern `adb shell pm grant/revoke <package> <permission>`. Die Berechtigung muss in der `AndroidManifest.xml` der App deklariert sein. Dieses Tool funktioniert nur für Berechtigungen vom Typ `dangerous` (Runtime-Berechtigungen); normale und Signatur-Berechtigungen können auf diese Weise nicht geändert werden.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| action | string | ✓ | `grant` zum Gewähren der Berechtigung, `revoke` zum Entziehen |
| package | string | ✓ | Paketname der App, z. B. `com.example.myapp` |
| permission | string | ✓ | Vollständiger Berechtigungsname, z. B. `android.permission.CAMERA` |
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
