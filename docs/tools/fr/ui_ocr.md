# ui_ocr

Extraire le texte de l'écran avec OCR (reconnaissance optique de caractères).

## Description

Capture une capture d'écran et exécute l'OCR pour extraire le texte visible de l'écran ou d'une région spécifique. Renvoie le texte avec les coordonnées du rectangle de délimitation pour chaque bloc de texte détecté.

Utile pour lire du texte rendu dans des images, des polices personnalisées ou des vues dessinées dynamiquement où l'arbre d'accessibilité UIAutomator n'a pas d'attributs de texte.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| region | object | | Recadrer une région spécifique de l'écran avant l'OCR |
| region.x | number | | Bord gauche en pixels |
| region.y | number | | Bord supérieur en pixels |
| region.width | number | | Largeur en pixels |
| region.height | number | | Hauteur en pixels |
| serial | string | | Numéro de série optionnel de l'appareil |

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
