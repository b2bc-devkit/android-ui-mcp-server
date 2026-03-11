# adb_app_logs

Récupérer des logs complets et catégorisés d'une application Android.

## Description

Récupère les logs de plusieurs sources et les organise en catégories : logs d'application Java/Kotlin, logs de console JavaScript WebView/React Native/Capacitor, logs NDK C/C++ natifs, logs système (ActivityManager, PackageManager) et logs de plantage (FATAL EXCEPTIONS, ANR, plantages natifs).

Prend en charge le polling incrémental (`incrementalMode`) pour n'obtenir que les logs depuis le dernier appel – utile pour la surveillance continue sans doublons.

Le filtrage des logs utilise `adb logcat` avec un filtrage basé sur le PID dérivé du nom de package pour s'assurer que seuls les logs de l'application cible sont renvoyés.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| packageName | string | ✓ | — | Nom de package de l'application, ex. `com.example.myapp` |
| lines | number | | 200 | Nombre max de lignes de log par catégorie |
| logLevel | string | | `DEBUG` | Niveau minimum : `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Inclure les logs d'application Java/Kotlin |
| includeWebViewLogs | boolean | | true | Inclure les logs de console JS WebView/React Native |
| includeNativeLogs | boolean | | true | Inclure les logs NDK C/C++ natifs |
| includeSystemLogs | boolean | | true | Inclure les logs système liés à l'app |
| includeCrashLogs | boolean | | true | Inclure les logs de plantage et traces de pile |
| since | string | | — | Retourner uniquement les logs depuis cet horodatage (ex. `"MM-DD HH:MM:SS.mmm"` ou relatif `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Retourner uniquement les logs depuis le dernier appel pour ce package |
| clearBuffer | boolean | | false | Vider le tampon logcat avant la lecture |
| serial | string | | — | Numéro de série du périphérique cible quand plusieurs sont connectés |

## Notes

- Les logs WebView peuvent contenir des doublons si `includeWebViewLogs` et `includeAppLogs` sont tous deux activés.
- `incrementalMode` suit le dernier horodatage de sondage par package en mémoire pour la durée de la session du serveur MCP.
- Utilisez `since` pour des requêtes historiques ponctuelles ; utilisez `incrementalMode` pour des boucles de polling répétées.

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
