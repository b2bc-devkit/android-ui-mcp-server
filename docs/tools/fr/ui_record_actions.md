# ui_record_actions

Démarrer ou arrêter l'enregistrement d'événements d'interaction UI sur l'appareil.

## Description

Démarre une session d'enregistrement qui capture les interactions UI initiées par l'utilisateur (taps, swipes, appuis de touches, saisie de texte) depuis le flux d'événements de l'appareil. L'enregistrement peut ensuite être rejoué avec `ui_play_actions`.

Les interactions physiques sont capturées via `getevent`, donc les événements initiés par les outils ADB pendant l'enregistrement sont également capturés.

### Actions

| Action | Description |
|--------|-------------|
| `start` | Commencer une nouvelle session d'enregistrement |
| `stop` | Terminer la session d'enregistrement active et renvoyer les actions enregistrées |
| `status` | Vérifier si un enregistrement est actuellement actif |

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| action | string | ✓ | `start`, `stop` ou `status` |
| serial | string | | Numéro de série optionnel de l'appareil |

## Exemples

Démarrer l'enregistrement :
```json
{ "action": "start" }
```

Arrêter et récupérer les actions :
```json
{ "action": "stop" }
```
