# ui_grant_permission

Eine Runtime-Berechtigung für eine App über einen Systemdialog oder ADB gewähren.

## Beschreibung

Versucht, einer App eine Runtime-Berechtigung zu gewähren. Zunächst wird versucht, die entsprechende Schaltfläche in einem sichtbaren Berechtigungsdialog zu finden und zu klicken. Wenn kein Dialog vorhanden ist, wird auf `adb shell pm grant` zurückgegriffen.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Paketname der App, z. B. `com.example.myapp` |
| permission | string | ✓ | Vollständiger Berechtigungsname, z. B. `android.permission.CAMERA` |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.ACCESS_FINE_LOCATION"
}
```
