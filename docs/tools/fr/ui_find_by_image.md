# ui_find_by_image

Trouver un élément UI en correspondant une image modèle sur l'écran.

## Description

Prend une image modèle (soit depuis un chemin de fichier, soit encodée en base64) et la recherche sur l'écran actuel de l'appareil en utilisant la correspondance de modèle. Renvoie la ou les coordonnées à l'écran où le modèle a été trouvé.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| templatePath | string | (ou base64) | — | Chemin du fichier image modèle |
| templateBase64 | string | (ou path) | — | Image modèle encodée en base64 |
| threshold | number | | 0.8 | Seuil de correspondance (0–1). Plus élevé = correspondance plus stricte |
| returnAll | boolean | | false | Renvoyer toutes les correspondances au-dessus du seuil. Par défaut, renvoie uniquement la meilleure correspondance. |
| serial | string | | — | Numéro de série optionnel de l'appareil |

## Notes

- L'image modèle doit être une portion recadrée de l'écran à la même résolution que l'appareil.
- Des valeurs de `threshold` plus basses permettent une correspondance plus tolérante mais peuvent renvoyer des faux positifs.

## Exemples

```json
{
  "templatePath": "/path/to/button_template.png",
  "threshold": 0.9
}
```

```json
{
  "templateBase64": "<base64 string>",
  "returnAll": true,
  "threshold": 0.75
}
```
