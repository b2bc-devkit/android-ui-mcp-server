# pw_set_value

Définir la valeur d'un élément de saisie dans le WebView avec un sélecteur de style Playwright.

## Description

Définit directement la propriété `.value` d'un élément de saisie via le moteur d'automatisation Playwright injecté et déclenche les événements appropriés (`input`, `change`). Contrairement à `pw_fill`, ceci est de plus bas niveau et peut contourner certains gestionnaires d'événements au niveau du framework.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| selector | string | ✓ | — | Sélecteur de style Playwright |
| value | string | ✓ | — | Valeur à définir sur l'élément de saisie |
| timeout | number | | défaut navigateur | Délai d'attente de l'opération Playwright en millisecondes |
| timeoutMs | number | | 30000 | Délai d'attente RPC CDP en millisecondes |
| packageName | string | | — | Nom de package optionnel pour une sélection explicite du WebView |

## Notes

- Préférez `pw_fill` pour les champs React/Angular/Vue afin de déclencher correctement la détection de changement du framework
- Utilisez `pw_set_value` lorsqu'une affectation directe de propriété est requise

## Exemples

```json
{ "selector": "input#quantity", "value": "5" }
```
