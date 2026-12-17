# adb_app_logs

Obtenir des journaux complets et catégorisés d'une application Android.

## Description

Récupère les journaux provenant de plusieurs sources et les organise en catégories : journaux d'application Java/Kotlin, journaux de console JavaScript WebView/React Native/Capacitor, journaux natifs C/C++ NDK, journaux système (ActivityManager, PackageManager) et journaux de crash (FATAL EXCEPTIONS, ANR, crashes natifs).

Prend en charge l'interrogation incrémentale (`incrementalMode`) afin de n'obtenir que les journaux depuis le dernier appel — utile pour une surveillance continue sans entrées en double.

Le filtrage des journaux utilise `adb logcat` avec un filtrage basé sur le PID dérivé du nom du package, garantissant que seuls les journaux de l'application cible sont renvoyés.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| count | number |  | Nombre maximum de lignes de journal par catégorie |
| package | string | ✓ | Nom du package de l'application, par ex. `com.example.myapp` |
| serial | string |  | Numéro de série de l'appareil cible lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Les journaux WebView peuvent contenir des entrées en double si `includeWebViewLogs` et `includeAppLogs` sont tous deux activés.
- `incrementalMode` suit l'horodatage de la dernière interrogation par package en mémoire pendant la durée de vie de la session du serveur MCP.
- Utilisez `since` pour des requêtes historiques ponctuelles ; utilisez `incrementalMode` pour des boucles d'interrogation répétées.

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
