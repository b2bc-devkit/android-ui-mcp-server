# adb_wifi_connect

Se connecter à un appareil Android via ADB WiFi.

## Description

Établit une connexion ADB à un appareil via le réseau. L'appareil doit avoir le **débogage sans fil** (Android 11+) ou **ADB over WiFi** activé dans les Options de développement.

`ip` ou `host` peuvent être utilisés indifféremment.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| ip | string | (ou host) | — | Adresse IP de l'appareil, par ex. `192.168.1.100`. Peut inclure le port : `192.168.1.100:5555`. Alias de `host`. |
| host | string | (ou ip) | — | Nom d'hôte ou adresse IP de l'appareil. Alias de `ip`. |
| port | number | | 5555 | Port ADB sur l'appareil |

## Exemples

```json
{ "ip": "192.168.1.100" }
```

```json
{ "host": "192.168.1.100", "port": 5555 }
```
