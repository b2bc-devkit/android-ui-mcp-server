# ui_press_key

Envoyer un événement de touche à l'appareil Android.

## Description

Envoie un événement `KEYCODE_*` via `adb shell input keyevent`. Prend en charge les touches nommées (par ex., `home`, `back`, `enter`, `volume_up`) et les codes de touche numériques directs.

### Noms de touches courants

| Touche | Description |
|--------|-------------|
| `home` | Bouton Accueil (KEYCODE_HOME) |
| `back` | Bouton Retour (KEYCODE_BACK) |
| `enter` | Touche Entrée |
| `space` | Barre d'espace |
| `delete` / `backspace` | Supprimer/retour arrière |
| `volume_up` / `volume_down` | Touches de volume |
| `power` | Bouton d'alimentation |
| `dpad_up/down/left/right` | Navigation D-pad |
| `copy` / `paste` / `cut` | Raccourcis presse-papiers |
| `screenshot` | Touche de capture d'écran |
| `app_switch` | Touche des applications récentes |
| `escape` | Touche Échap |

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| keycode | string | ✓ | Nom de la touche (voir le tableau) ou un code de touche Android numérique |
| serial | string |  | Numéro de série optionnel de l'appareil |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
