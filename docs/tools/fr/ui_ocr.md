# ui_ocr

Extraire le texte de l'écran avec OCR (reconnaissance optique de caractères).

## Description

Capture une capture d'écran et exécute l'OCR pour extraire le texte visible de l'écran ou d'une région spécifique. Renvoie le texte avec les coordonnées du rectangle de délimitation pour chaque bloc de texte détecté.

Utile pour lire du texte rendu dans des images, des polices personnalisées ou des vues dessinées dynamiquement où l'arbre d'accessibilité UIAutomator n'a pas d'attributs de texte.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| language | string |  | `eng` | Code de langue OCR (défaut : eng). Exemples : eng, pol, deu, fra, spa |
| region | object |  | — | Recadrer une région spécifique de l'écran avant l'OCR |
| returnWords | boolean |  | `false` | Inclure les cadres de délimitation au niveau des mots dans le résultat (défaut : false) |
| serial | string |  | — | Numéro de série optionnel de l'appareil |
<!-- TOOL_PARAMETERS_END -->

## Exemples

OCR plein écran :
```json
{}
```

OCR d'une région :
```json
{
  "region": { "x": 0, "y": 200, "width": 1080, "height": 300 }
}
```
