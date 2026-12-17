# ui_get_clickable_elements

Obtenir tous les éléments interactifs (cliquables/focalisables) de la hiérarchie UI actuelle.

## Description

Récupère la hiérarchie UI actuelle et ne renvoie que les éléments qui sont cliquables ou focalisables, avec leurs étiquettes de texte, resource IDs, descriptions de contenu et coordonnées de tap centrales.

Utilisez ceci lorsque vous avez besoin de trouver rapidement tous les éléments interactifs sans analyser l'arbre UI complet.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| includeFocusable | boolean | | true | Inclure également les éléments focalisables qui ne sont pas explicitement cliquables |
| packageName | string | | — | Filtrer par nom de package — ne renvoyer que les éléments de ce package |
| serial | string | | — | Numéro de série de l'appareil (optionnel, utilise le premier appareil si omis) |

## Exemples

```json
{}
```

```json
{ "packageName": "com.example.app", "includeFocusable": false }
```
