# adb_screenshot

Capturer une capture d'écran de l'appareil Android connecté.

## Description

Capture l'écran actuel et la renvoie sous forme de PNG encodé en base64. Optionnellement, recadre une région spécifique de l'écran.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| outputPath | string | | Chemin local pour enregistrer la capture d'écran (optionnel — utilise un répertoire temporaire si non fourni) |
| region | object | | Recadrer une région spécifique de l'écran en pixels |
| region.x | number | (si region) | Bord gauche de la région en pixels |
| region.y | number | (si region) | Bord supérieur de la région en pixels |
| region.width | number | (si region) | Largeur de la région en pixels |
| region.height | number | (si region) | Hauteur de la région en pixels |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Notes

- Renvoie toujours un PNG encodé en base64 quel que soit `outputPath`.
- Utilisez `region` pour des captures d'écran recadrées, par ex. pour ne capturer qu'une zone d'élément UI spécifique.

## Exemples

Plein écran :
```json
{}
```

Région recadrée :
```json
{
  "region": { "x": 0, "y": 0, "width": 400, "height": 200 }
}
```
