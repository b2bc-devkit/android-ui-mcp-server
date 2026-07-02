# ui_rotate

Faire pivoter l'écran de l'appareil.

## Description

Définit l'orientation de l'écran en mode portrait, paysage ou rotation automatique.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| orientation | string | ✓ | `portrait`, `landscape`, `portrait_reverse`, `landscape_reverse` ou `auto` |
| serial | string | | Numéro de série de l'appareil (facultatif) |

## Exemples

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
