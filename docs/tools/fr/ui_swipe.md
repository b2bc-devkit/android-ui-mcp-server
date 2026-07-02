# ui_swipe

Effectuer un geste de balayage (swipe) sur l'écran de l'appareil Android.

## Description

Simule un balayage d'une coordonnée à une autre. Peut être utilisé pour faire défiler, balayer des cartes, rejeter des notifications et d'autres interactions basées sur des gestes.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| startX | number | ✓ | Coordonnée X de départ en pixels |
| startY | number | ✓ | Coordonnée Y de départ en pixels |
| endX | number | ✓ | Coordonnée X d'arrivée en pixels |
| endY | number | ✓ | Coordonnée Y d'arrivée en pixels |
| duration | number | | Durée du balayage en millisecondes (par défaut : 300) |
| serial | string | | Numéro de série de l'appareil (facultatif) |

## Exemples

Balayer vers le haut (défilement vers le bas) :
```json
{ "startX": 540, "startY": 1400, "endX": 540, "endY": 400 }
```

Balayer vers la droite (retour en arrière) :
```json
{ "startX": 50, "startY": 960, "endX": 900, "endY": 960, "duration": 200 }
```
