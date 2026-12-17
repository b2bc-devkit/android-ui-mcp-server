# ui_scroll_to

Faire défiler l'écran ou un conteneur défilant pour amener un élément dans la vue.

## Description

Fait défiler dans la direction spécifiée jusqu'à ce que l'élément cible soit visible, ou fait défiler vers un élément spécifique identifié par un sélecteur. Prend en charge les conteneurs UI natifs défilants.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| selector | string | | Sélecteur XPath de l'élément cible vers lequel faire défiler |
| direction | string | | Direction du défilement : `up`, `down`, `left`, `right` |
| scrollSteps | number | | Nombre d'étapes de défilement (par défaut : 5) |
| containerSelector | string | | XPath du conteneur défilant (par défaut : première vue défilante) |
| serial | string | | Numéro de série de l'appareil (facultatif) |

## Exemples

Faire défiler vers le bas jusqu'à ce que l'élément soit visible :
```json
{ "selector": "//node[@text='Footer']", "direction": "down" }
```

Faire défiler vers la gauche dans une liste horizontale :
```json
{ "direction": "left", "scrollSteps": 3 }
```
