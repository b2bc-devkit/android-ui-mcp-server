# ui_get_element_bounds

Obtenir le rectangle de délimitation et les coordonnées du centre d'un élément UI.

## Description

Recherche dans la hiérarchie UI un élément correspondant aux critères donnés et renvoie ses limites à l'écran (`left`, `top`, `right`, `bottom`) et les coordonnées du centre (`centerX`, `centerY`).

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| className | string | | Nom de classe Android, par ex. `android.widget.Button` |
| text | string | | Correspondance de texte exacte |
| resourceId | string | | Resource ID, par ex. `com.example:id/submit` |
| contentDesc | string | | Description de contenu / étiquette d'accessibilité |
| packageName | string | | Filtre par nom de package |
| xpath | string | | XPath brut, par ex. `//node[@text="OK"]` |
| serial | string | | Numéro de série optionnel de l'appareil |

Au moins un critère de filtre doit être fourni.

## Exemples

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
