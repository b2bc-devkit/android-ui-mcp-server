# adb_app_logs

Obtenir des journaux complets et catégorisés d'une application Android.

## Description

Récupère les journaux provenant de plusieurs sources et les organise en catégories : journaux d'application Java/Kotlin, journaux de console JavaScript WebView/React Native/Capacitor, journaux natifs C/C++ NDK, journaux système (ActivityManager, PackageManager) et journaux de crash (FATAL EXCEPTIONS, ANR, crashes natifs).

Prend en charge l'interrogation incrémentale (`incrementalMode`) afin de n'obtenir que les journaux depuis le dernier appel — utile pour une surveillance continue sans entrées en double.

Le filtrage des journaux utilise `adb logcat` avec un filtrage basé sur le PID dérivé du nom du package, garantissant que seuls les journaux de l'application cible sont renvoyés.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| packageName | string | ✓ | — | Nom du package de l'application, par ex. `com.example.myapp` |
| lines | number | | 200 | Nombre maximum de lignes de journal par catégorie |
| logLevel | string | | `DEBUG` | Niveau minimum : `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Inclure les journaux d'application Java/Kotlin |
| includeWebViewLogs | boolean | | true | Inclure les journaux de console JS WebView/React Native |
| includeNativeLogs | boolean | | true | Inclure les journaux natifs C/C++ NDK |
| includeSystemLogs | boolean | | true | Inclure les journaux système liés à l'application |
| includeCrashLogs | boolean | | true | Inclure les journaux de crash et les traces de pile |
| since | string | | — | Ne renvoyer que les journaux depuis cet horodatage (par ex. `"MM-DD HH:MM:SS.mmm"`, ou relatif comme `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Ne renvoyer que les journaux depuis le dernier appel à cet outil pour ce package |
| clearBuffer | boolean | | false | Vider le tampon logcat avant la lecture |
| serial | string | | — | Numéro de série de l'appareil cible lorsque plusieurs appareils sont connectés |

## Notes

- Les journaux WebView peuvent contenir des entrées en double si `includeWebViewLogs` et `includeAppLogs` sont tous deux activés.
- `incrementalMode` suit l'horodatage de la dernière interrogation par package en mémoire pendant la durée de vie de la session du serveur MCP.
- Utilisez `since` pour des requêtes historiques ponctuelles ; utilisez `incrementalMode` pour des boucles d'interrogation répétées.

## Exemples

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
