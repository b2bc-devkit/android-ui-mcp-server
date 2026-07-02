# adb_wifi_disconnect

Se déconnecter d'un appareil ADB WiFi.

## Description

Déconnecte une connexion ADB WiFi active. Si aucune IP n'est fournie, se déconnecte de tous les appareils WiFi connectés.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|--------|--------|-------------|
| ip | string | | — | Adresse IP de laquelle se déconnecter. Omettre pour se déconnecter de tous les appareils WiFi. |
| port | number | | 5555 | Port ADB |

## Exemples

Se déconnecter d'un appareil spécifique :
```json
{ "ip": "192.168.1.100" }
```

Se déconnecter de tous les appareils WiFi :
```json
{}
```
