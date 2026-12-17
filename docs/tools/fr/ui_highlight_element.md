# ui_highlight_element

Mettre en surbrillance visuellement un élément UI sur l'écran de l'appareil.

## Description

Dessine une superposition colorée ou une bordure sur un élément UI identifié par XPath. Utile pour le débogage par capture d'écran — prenez une capture d'écran après la surbrillance pour confirmer visuellement quel élément a été ciblé.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| selector | string | ✓ | Sélecteur XPath identifiant l'élément à mettre en surbrillance |
| serial | string | | Numéro de série optionnel de l'appareil |

## Exemples

```json
{ "selector": "//node[@text='Login']" }
```
