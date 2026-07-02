# adb_run_as_shell

Exécuter une commande shell sur l'appareil avec Android `run-as` (contexte UID de l'application).

## Description

Exécute une commande shell comme si elle était exécutée par l'application elle-même, dans son propre contexte UID. Utile pour lire les fichiers privés de l'application, accéder au stockage interne de l'application ou exécuter des binaires fournis avec l'application.

> **Note** : `run-as` ne fonctionne qu'avec les applications déboguables. Les builds de production ou les applications système peuvent le refuser.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| packageName | string | ✓ | Nom du package Android à utiliser, par ex. `com.example.myapp` |
| command | string | ✓ | Commande shell à exécuter dans le contexte run-as |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Exemples

```json
{
  "packageName": "com.example.myapp",
  "command": "ls /data/user/0/com.example.myapp/files"
}
```

```json
{
  "packageName": "com.example.myapp",
  "command": "cat /data/user/0/com.example.myapp/shared_prefs/settings.xml"
}
```
