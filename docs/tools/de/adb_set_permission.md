# adb_set_permission

Eine Android-Runtime-Berechtigung für eine installierte App gewähren oder entziehen.

## Beschreibung

Verwendet intern `adb shell pm grant/revoke <package> <permission>`. Die Berechtigung muss in der `AndroidManifest.xml` der App deklariert sein. Dieses Tool funktioniert nur für Berechtigungen vom Typ `dangerous` (Runtime-Berechtigungen); normale und Signatur-Berechtigungen können auf diese Weise nicht geändert werden.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Paketname der App, z. B. `com.example.myapp` |
| permission | string | ✓ | — | Vollständiger Berechtigungsname, z. B. `android.permission.CAMERA` |
| action | string | | `grant` | `grant` zum Gewähren der Berechtigung, `revoke` zum Entziehen |
| serial | string | | — | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Beispiele

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
