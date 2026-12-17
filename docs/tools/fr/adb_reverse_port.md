# adb_reverse_port

Gérer la redirection de ports inverse ADB de l'appareil vers la machine hôte.

## Description

Redirige un port sur l'appareil Android vers un port sur la machine hôte. Cela permet aux applications s'exécutant sur l'appareil de se connecter aux services exécutés sur la machine de développement (par ex., un serveur API local).

### Actions

| Action | Description |
|--------|-------------|
| `add` | Rediriger `device tcp:<remotePort>` → `host tcp:<localPort>` |
| `remove` | Supprimer une règle de redirection inverse |
| `list` | Lister toutes les redirections inverses actives |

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
  "remote": "tcp:8080",
  "local": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
