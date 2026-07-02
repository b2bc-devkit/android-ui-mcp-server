# adb_hot_reload

Hot Reload eines neu gebauten APK durchführen, wobei App-Daten und Berechtigungen erhalten bleiben.

## Beschreibung

Installiert das neue APK über die bestehende Installation (App-Daten und Berechtigungen bleiben erhalten), stoppt die App dann und startet sie neu. Dies ist schneller als eine vollständige Neuinstallation und vermeidet den Verlust von Benutzerdaten oder das erneute Gewähren von Berechtigungen.

Das Tool speichert den zuletzt verwendeten `apkPath` und `packageName` im Speicher für die Lebensdauer der MCP-Server-Sitzung. Bei wiederholten Aufrufen innerhalb derselben Sitzung können Sie beide weglassen und die zwischengespeicherten Werte werden wiederverwendet — rufen Sie einfach `adb_hot_reload` nach dem ersten Aufruf ohne Argumente auf.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| apkPath | string | (erster Aufruf) | Pfad zur neu gebauten APK-Datei. Optional, falls zuvor angegeben — der zuletzt verwendete Pfad wird automatisch zwischengespeichert. |
| packageName | string | (erster Aufruf) | Paketname der App. Beim ersten Aufruf erforderlich; für nachfolgende Aufrufe zwischengespeichert. |
| serial | string | | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |

## Hinweise

- Wenn die App noch nicht installiert wurde, greift das Tool auf eine Neuinstallation zurück.
- Die Zwischenspeicherung gilt nur für die aktuelle MCP-Server-Sitzung; starten Sie den Server neu, um sie zurückzusetzen.

## Beispiele

Erster Aufruf:
```json
{
  "apkPath": "/path/to/app/build/outputs/apk/debug/app-debug.apk",
  "packageName": "com.example.myapp"
}
```

Nachfolgende Aufrufe — wiederholt mit zwischengespeichertem Pfad:
```json
{}
```
