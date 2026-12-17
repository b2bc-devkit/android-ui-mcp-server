# pw_react_click

Clique sur un composant React en résolvant son arbre fiber et en invoquant le gestionnaire directement depuis memoizedProps.

## Description

Contrairement à `pw_click`, cet outil utilise UNIQUEMENT le chemin fiber de React — aucun événement DOM n'est émis. C'est l'approche recommandée pour les applications React 18+ où l'émission d'un `MouseEvent` synthétique ne se propage pas à travers la délégation d'événements de React sur le conteneur racine.

L'outil remonte l'arbre fiber depuis l'élément DOM correspondant pour trouver le gestionnaire le plus proche dans `memoizedProps` et l'appelle avec un objet d'événement synthétique.

Prend en charge la recherche d'éléments par sélecteur CSS (`selector`) ou par contenu textuel visible (`textContent`). Utilisez `eventType` pour déclencher `onClick` (par défaut), `onContextMenu` ou `onMouseDown`. Utilisez `maxFiberDepth` pour contrôler la profondeur de parcours de l'arbre fiber (par défaut : 15).

Retourne `success`, `foundAt` (profondeur fiber), `elementTag` et `handlerName`.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur CSS pour trouver l'élément cible. Soit `selector` soit `textContent` est requis |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Aucun événement DOM n'est émis — seul le gestionnaire React est invoqué directement
- Préféré à `pw_click` pour les applications React 18+
- Utilisez `textContent` lorsque la cible n'a pas de sélecteur CSS stable

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
