# ui_swipe

Effectuer un geste de balayage (swipe) sur l'écran de l'appareil Android.

## Description

Simule un balayage d'une coordonnée à une autre. Peut être utilisé pour faire défiler, balayer des cartes, rejeter des notifications et d'autres interactions basées sur des gestes.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| durationMs | number |  | Durée du balayage en millisecondes (par défaut : 300) |
| serial | string |  | Numéro de série de l'appareil (facultatif) |
| x1 | number | ✓ | Coordonnée X de départ en pixels |
| x2 | number | ✓ | Coordonnée X d'arrivée en pixels |
| y1 | number | ✓ | Coordonnée Y de départ en pixels |
| y2 | number | ✓ | Coordonnée Y d'arrivée en pixels |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x1": 540,
  "y1": 1400,
  "x2": 540,
  "y2": 400
}
```
<!-- TOOL_EXAMPLES_END -->
