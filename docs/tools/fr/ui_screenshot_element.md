# ui_screenshot_element

Prendre une capture d'écran d'un élément UI spécifique.

## Description

Capture uniquement la zone de l'écran occupée par l'élément UI identifié par le sélecteur XPath donné. Renvoie une image PNG encodée en base64 de la région de l'élément découpée.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| selector | string | ✓ | Sélecteur XPath pour identifier l'élément |
| serial | string | | Numéro de série de l'appareil (facultatif) |

## Exemples

```json
{ "selector": "//node[@resource-id='com.example:id/profileImage']" }
```

```json
{ "selector": "//node[@text='Submit']" }
```
