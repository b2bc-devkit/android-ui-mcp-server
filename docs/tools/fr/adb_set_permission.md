# adb_set_permission

Accorder ou révoquer une permission d'exécution Android pour une application installée.

## Description

Utilise `adb shell pm grant/revoke <package> <permission>` en interne. La permission doit être déclarée dans le `AndroidManifest.xml` de l'application. Cet outil ne fonctionne qu'avec les permissions de type `dangerous` (permissions d'exécution) ; les permissions normal et signature ne peuvent pas être modifiées de cette façon.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| packageName | string | ✓ | — | Nom du package de l'application, par ex. `com.example.myapp` |
| permission | string | ✓ | — | Nom complet de la permission, par ex. `android.permission.CAMERA` |
| action | string | | `grant` | `grant` pour accorder la permission, `revoke` pour la refuser |
| serial | string | | — | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Exemples

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
