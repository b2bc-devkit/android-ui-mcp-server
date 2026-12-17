# adb_get_memory_usage

Obtenir les statistiques d'utilisation de la mémoire d'une application Android.

## Description

Renvoie la répartition PSS (Proportional Set Size) incluant le tas natif, le tas Dalvik, les graphismes, la pile et la mémoire totale. Toutes les valeurs sont en kilo-octets.

Utilise `adb shell dumpsys meminfo <packageName>` en interne.

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| packageName | string | ✓ | Nom du package de l'application, par ex. `com.example.myapp` |
| serial | string | | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |

## Exemples

```json
{ "packageName": "com.example.myapp" }
```
