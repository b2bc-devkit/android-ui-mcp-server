# adb_pull

Récupérer un fichier de l'appareil Android connecté vers la machine locale.

## Description

Transfère un fichier du système de fichiers de l'appareil vers un chemin local avec `adb pull`.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Chemin local où le fichier doit être enregistré |
| remotePath | string | ✓ | Chemin sur l'appareil, par ex. `/sdcard/DCIM/photo.jpg` |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
