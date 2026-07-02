# adb_hot_reload

Recharger à chaud un APK reconstruit, en préservant les données et les permissions de l'application.

## Description

Installe le nouvel APK par-dessus l'installation existante (en conservant les données et les permissions de l'application), puis arrête et relance l'application. Ceci est plus rapide qu'une réinstallation complète et évite de perdre les données utilisateur ou de devoir réaccorder les permissions.

L'outil met en cache les derniers `apkPath` et `packageName` utilisés en mémoire pendant la durée de vie de la session du serveur MCP. Lors d'appels répétés dans la même session, vous pouvez omettre les deux et les valeurs en cache seront réutilisées — appelez simplement `adb_hot_reload` sans arguments après le premier appel.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| apkPath | string | (premier appel) | Chemin du fichier APK reconstruit. Optionnel si déjà fourni — le dernier chemin utilisé est mis en cache automatiquement. |
| packageName | string | (premier appel) | Nom du package de l'application. Requis au premier appel ; mis en cache pour les appels suivants. |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Notes

- Si l'application n'a pas encore été installée, l'outil effectue une installation neuve.
- La mise en cache ne dure que pour la session actuelle du serveur MCP ; redémarrez le serveur pour réinitialiser.

## Exemples

Premier appel :
```json
{
  "apkPath": "/path/to/app/build/outputs/apk/debug/app-debug.apk",
  "packageName": "com.example.myapp"
}
```

Appels suivants — réexécution avec le chemin en cache :
```json
{}
```
