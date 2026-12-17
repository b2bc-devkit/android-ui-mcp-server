# adb_install

Installer un fichier APK sur l'appareil Android connecté.

## Description

Installe l'APK donné avec `adb install`. Prend en charge la réinstallation par-dessus une version existante (en conservant les données) et l'octroi automatique de toutes les permissions d'exécution au moment de l'installation.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| apkPath | string | ✓ | Chemin du fichier APK à installer |
| replace | boolean |  | Réinstaller si déjà installé (conserve les données) |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "apkPath": "/path/to/app-debug.apk"
}
```
<!-- TOOL_EXAMPLES_END -->
