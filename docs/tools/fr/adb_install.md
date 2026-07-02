# adb_install

Installer un fichier APK sur l'appareil Android connecté.

## Description

Installe l'APK donné avec `adb install`. Prend en charge la réinstallation par-dessus une version existante (en conservant les données) et l'octroi automatique de toutes les permissions d'exécution au moment de l'installation.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| apkPath | string | ✓ | — | Chemin du fichier APK à installer |
| reinstall | boolean | | false | Réinstaller si déjà installé (conserve les données) |
| grantPermissions | boolean | | false | Accorder toutes les permissions d'exécution lors de l'installation |
| serial | string | | — | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Exemples

```json
{ "apkPath": "/path/to/app-debug.apk" }
```

```json
{
  "apkPath": "/path/to/app-debug.apk",
  "reinstall": true,
  "grantPermissions": true
}
```
