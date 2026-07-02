# pw_react_set_input

Définit une valeur dans un champ de saisie contrôlé par React en utilisant le setter natif et en émettant les événements input/change.

## Description

Définit une valeur dans un champ de saisie contrôlé par React en utilisant le setter de valeur natif et en émettant les événements `input`/`change` pour déclencher les mises à jour d'état de React. Cela contourne le système d'événements synthétiques de React et met à jour directement la valeur du champ de saisie DOM sous-jacent, ce qui est nécessaire pour les composants contrôlés par React qui ignorent les assignations programmatiques de `value` effectuées via une mutation DOM standard.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| selector | string | yes | — | Sélecteur CSS de l'élément de saisie cible |
| value | string | yes | — | Valeur à définir dans le champ de saisie |
| events | string[] | | ["input", "change"] | Événements à émettre après la définition de la valeur |
| timeoutMs | number | | 30000 | Délai d'expiration CDP RPC en millisecondes |
| packageName | string | | — | Nom de package optionnel pour la sélection explicite du WebView |

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Utilise le setter de valeur natif pour contourner la protection de champ contrôlé de React
- Émet les événements `input` et `change` par défaut pour déclencher les mises à jour d'état de React
- Utilisez `events` pour personnaliser les événements émis après la définition de la valeur

## Exemples

```json
{ "selector": "#email", "value": "user@example.com" }
```

```json
{ "selector": "input[name='qty']", "value": "3", "events": ["input"] }
```
