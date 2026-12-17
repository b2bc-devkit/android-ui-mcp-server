# adb_shell

Exécuter une commande shell sur l'appareil Android connecté.

## Description

Exécute une commande shell arbitraire via `adb shell` et renvoie sa sortie. Peut être utilisé pour interroger l'état de l'appareil, gérer les packages, inspecter le système de fichiers, et plus encore.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| command | string | ✓ | La commande shell à exécuter |
| runAs | string |  | Nom de package facultatif pour exécuter la commande dans le contexte `run-as <package>` |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| timeoutMs | number |  | Indication de délai facultative en millisecondes |
<!-- TOOL_PARAMETERS_END -->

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
