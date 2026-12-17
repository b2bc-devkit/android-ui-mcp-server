# adb_push

Envoyer un fichier de la machine locale vers l'appareil Android connecté.

## Description

Transfère un fichier local vers le système de fichiers de l'appareil avec `adb push`.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Chemin local du fichier à envoyer |
| remotePath | string | ✓ | Chemin distant sur l'appareil où le fichier doit être enregistré |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
