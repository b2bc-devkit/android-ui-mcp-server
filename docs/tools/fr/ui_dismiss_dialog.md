# ui_dismiss_dialog

Trouver et cliquer automatiquement sur un bouton dans un dialogue ou une popup de permission.

## Description

Analyse la hiérarchie UI à la recherche d'étiquettes de boutons de dialogue/popup courantes et clique sur le bouton approprié. Cet outil gère les dialogues de permission système, les dialogues de confirmation et les dialogues d'alerte personnalisés sans avoir besoin de connaître le texte exact du bouton.

### Jeux d'étiquettes intégrés

- **Accepter** (par défaut) : Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Rejeter** : Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Les étiquettes personnalisées sont vérifiées avant les jeux intégrés.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| action | string | | `accept` | `accept` clique sur Allow/OK/Grant/etc. `reject` clique sur Deny/Cancel/etc. |
| customLabels | string[] | | — | Étiquettes de boutons personnalisées à rechercher (vérifiées avant les étiquettes intégrées) |
| serial | string | | — | Numéro de série optionnel de l'appareil |

## Exemples

Accepter un dialogue de permission :
```json
{}
```

Fermer/annuler un dialogue :
```json
{ "action": "reject" }
```

Étiquette de bouton personnalisée :
```json
{ "customLabels": ["Got it", "Understood"] }
```
