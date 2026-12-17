# ui_get_ui_tree

Récupérer l'arbre d'accessibilité UI complet de l'écran actuel.

## Description

Renvoie la hiérarchie XML brute d'UIAutomator2 de tous les éléments UI visibles. Utile pour comprendre la structure complète de l'écran, inspecter les attributs des éléments et construire des sélecteurs XPath.

La sortie peut être volumineuse pour les écrans complexes. Utilisez `ui_find_elements` ou `ui_get_clickable_elements` pour des requêtes ciblées.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

```json
{}
```
