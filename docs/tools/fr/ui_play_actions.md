# ui_play_actions

Rejouer une séquence d'actions UI précédemment enregistrée.

## Description

Rejoue une liste d'actions UI (clics, taps, swipes, saisie de texte, appuis de touches, attentes) sur l'appareil. Les actions peuvent être fournies directement ou chargées depuis une session d'enregistrement précédemment sauvegardée.

Les actions sont rejouées dans l'ordre avec leur minutage d'origine (avec un multiplicateur de vitesse optionnel).

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| actions | array<object> | ✓ | Tableau d'objets d'action à rejouer |
| serial | string |  | Numéro de série optionnel de l'appareil |
<!-- TOOL_PARAMETERS_END -->

## Format d'action

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "actions": [
    {
      "type": "click",
      "xpath": "//node[@text='Login']"
    }
  ]
}
```
<!-- TOOL_EXAMPLES_END -->
