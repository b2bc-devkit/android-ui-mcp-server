# ui_dismiss_dialog

Trouver et cliquer automatiquement sur un bouton dans un dialogue ou une popup de permission.

## Description

Analyse la hiérarchie UI à la recherche d'étiquettes de boutons de dialogue/popup courantes et clique sur le bouton approprié. Cet outil gère les dialogues de permission système, les dialogues de confirmation et les dialogues d'alerte personnalisés sans avoir besoin de connaître le texte exact du bouton.

### Jeux d'étiquettes intégrés

- **Accepter** (par défaut) : Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Rejeter** : Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Les étiquettes personnalisées sont vérifiées avant les jeux intégrés.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| buttonText | string |  | Texte du bouton de la boîte de dialogue à cliquer ("OK" par défaut) |
| serial | string |  | Numéro de série optionnel de l'appareil |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
