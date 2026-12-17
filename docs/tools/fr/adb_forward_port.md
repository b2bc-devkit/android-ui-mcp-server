# adb_forward_port

Gérer la redirection de ports ADB entre la machine hôte et l'appareil Android.

## Description

Redirige un port TCP local sur la machine hôte vers un port ou un socket abstrait sur l'appareil. Prend également en charge la redirection inverse (appareil → hôte) ainsi que le listage ou la suppression des redirections existantes.

### Actions

| Action | Description |
|--------|-------------|
| `add` | Rediriger `host tcp:<localPort>` → `device <remote>` |
| `remove` | Supprimer une règle de redirection pour `localPort` |
| `list` | Lister toutes les redirections de ports actives |

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| local | string | ✓ | Spécification du point de terminaison local, p. ex. 'tcp:8080' |
| remote | string | ✓ | Cible sur l'appareil, par ex. `tcp:8080` ou `localabstract:my_socket` |
| serial | string | ✓ | Numéro de série optionnel de l'appareil |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "serial": "emulator-5554",
  "local": "tcp:8080",
  "remote": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
