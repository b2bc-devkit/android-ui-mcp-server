# ui_find_by_image

Trouver un élément UI en correspondant une image modèle sur l'écran.

## Description

Prend une image modèle (soit depuis un chemin de fichier, soit encodée en base64) et la recherche sur l'écran actuel de l'appareil en utilisant la correspondance de modèle. Renvoie la ou les coordonnées à l'écran où le modèle a été trouvé.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil |
| templateBase64 | string | ✓ | Image modèle encodée en base64 |
| threshold | number |  | Seuil de correspondance (0–1). Plus élevé = correspondance plus stricte |
<!-- TOOL_PARAMETERS_END -->

## Notes

- L'image modèle doit être une portion recadrée de l'écran à la même résolution que l'appareil.
- Des valeurs de `threshold` plus basses permettent une correspondance plus tolérante mais peuvent renvoyer des faux positifs.

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "templateBase64": "<base64-encoded-image>"
}
```
<!-- TOOL_EXAMPLES_END -->
