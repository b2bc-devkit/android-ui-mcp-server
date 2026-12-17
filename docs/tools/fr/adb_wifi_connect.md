# adb_wifi_connect

Se connecter à un appareil Android via ADB WiFi.

## Description

Établit une connexion ADB à un appareil via le réseau. L'appareil doit avoir le **débogage sans fil** (Android 11+) ou **ADB over WiFi** activé dans les Options de développement.

`ip` ou `host` peuvent être utilisés indifféremment.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| host | string | ✓ | Nom d'hôte ou adresse IP de l'appareil. Alias de `ip`. |
| port | number | ✓ | Port ADB sur l'appareil |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
