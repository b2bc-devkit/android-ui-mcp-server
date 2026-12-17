# adb_wifi_disconnect

Se déconnecter d'un appareil ADB WiFi.

## Description

Déconnecte une connexion ADB WiFi active. Si aucune IP n'est fournie, se déconnecte de tous les appareils WiFi connectés.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| host | string | ✓ | Adresse IP de laquelle se déconnecter. Omettre pour se déconnecter de tous les appareils WiFi. |
| port | number | ✓ | Port ADB |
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
