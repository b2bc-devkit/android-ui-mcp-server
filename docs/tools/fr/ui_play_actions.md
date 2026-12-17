# ui_play_actions

Rejouer une séquence d'actions UI précédemment enregistrée.

## Description

Rejoue une liste d'actions UI (clics, taps, swipes, saisie de texte, appuis de touches, attentes) sur l'appareil. Les actions peuvent être fournies directement ou chargées depuis une session d'enregistrement précédemment sauvegardée.

Les actions sont rejouées dans l'ordre avec leur minutage d'origine (avec un multiplicateur de vitesse optionnel).

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| actions | array | (ou sessionId) | Tableau d'objets d'action à rejouer |
| sessionId | string | (ou actions) | ID d'une session précédemment enregistrée à rejouer |
| speedMultiplier | number | | Facteur de vitesse de rejeu (par ex., `2` = 2× plus rapide, `0.5` = demi-vitesse) |
| serial | string | | Numéro de série optionnel de l'appareil |

## Format d'action

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Exemples

```json
{
  "sessionId": "session-abc123",
  "speedMultiplier": 1.5
}
```
