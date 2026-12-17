# ui_grant_permission

Eine Runtime-Berechtigung für eine App über einen Systemdialog oder ADB gewähren.

## Beschreibung

Versucht, einer App eine Runtime-Berechtigung zu gewähren. Zunächst wird versucht, die entsprechende Schaltfläche in einem sichtbaren Berechtigungsdialog zu finden und zu klicken. Wenn kein Dialog vorhanden ist, wird auf `adb shell pm grant` zurückgegriffen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| package | string | ✓ | Paketname der App, z. B. `com.example.myapp` |
| permission | string | ✓ | Vollständiger Berechtigungsname, z. B. `android.permission.CAMERA` |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```
<!-- TOOL_EXAMPLES_END -->
