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

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| action | string | ✓ | `add`, `remove` ou `list` |
| remotePort | number | (add/remove) | Port TCP côté appareil |
| localPort | number | (add) | Port TCP côté hôte vers lequel rediriger |
| serial | string | | Numéro de série optionnel de l'appareil |

## Exemples

```json
{ "action": "add", "remotePort": 3000, "localPort": 3000 }
```

```json
{ "action": "list" }
```
