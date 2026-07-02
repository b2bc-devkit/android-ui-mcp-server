# ui_getTree

Récupérer l'arbre d'accessibilité UI complet de l'écran actuel.

## Description

Renvoie la hiérarchie XML brute d'UIAutomator2 de tous les éléments UI visibles. Utile pour comprendre la structure complète de l'écran, inspecter les attributs des éléments et construire des sélecteurs XPath.

La sortie peut être volumineuse pour les écrans complexes. Utilisez `ui_findElements` ou `ui_getClickableElements` pour des requêtes ciblées.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Exemples

```json
{}
```
