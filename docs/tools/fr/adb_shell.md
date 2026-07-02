# adb_shell

Exécuter une commande shell sur l'appareil Android connecté.

## Description

Exécute une commande shell arbitraire via `adb shell` et renvoie sa sortie. Peut être utilisé pour interroger l'état de l'appareil, gérer les packages, inspecter le système de fichiers, et plus encore.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| command | string | ✓ | La commande shell à exécuter |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Commandes courantes

| Commande | Description |
|----------|-------------|
| `pm list packages` | Lister tous les packages installés |
| `pm list packages -3` | Lister uniquement les packages tiers |
| `dumpsys battery` | État de la batterie |
| `getprop ro.build.version.release` | Version d'Android |
| `settings get global airplane_mode_on` | Obtenir un paramètre global |
| `input keyevent 26` | Appuyer sur le bouton d'alimentation |

## Exemples

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
