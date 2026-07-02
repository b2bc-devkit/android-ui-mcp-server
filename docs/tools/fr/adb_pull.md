# adb_pull

Récupérer un fichier de l'appareil Android connecté vers la machine locale.

## Description

Transfère un fichier du système de fichiers de l'appareil vers un chemin local avec `adb pull`.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| remotePath | string | ✓ | Chemin sur l'appareil, par ex. `/sdcard/DCIM/photo.jpg` |
| localPath | string | ✓ | Chemin local où le fichier doit être enregistré |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Exemples

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
