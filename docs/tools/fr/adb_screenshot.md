# adb_screenshot

Capturer une capture d'écran de l'appareil Android connecté.

## Description

Capture l'écran actuel et la renvoie sous forme de PNG encodé en base64. Optionnellement, recadre une région spécifique de l'écran.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| outputPath | string |  | Chemin local pour enregistrer la capture d'écran (optionnel — utilise un répertoire temporaire si non fourni) |
| quality | number |  | Qualité JPEG facultative (1-100). Si spécifiée, le mimeType est censé être image/jpeg (PNG est toujours retourné pour l'instant) |
| region | object |  | Recadrer une région spécifique de l'écran en pixels |
| scale | number |  | Facteur d'échelle facultatif à appliquer à la capture d'écran |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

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
