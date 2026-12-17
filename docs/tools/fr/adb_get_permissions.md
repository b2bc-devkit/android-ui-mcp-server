# adb_get_permissions

Lister toutes les permissions déclarées et demandées par un package, y compris leur statut d'octroi.

## Description

Renvoie toutes les permissions déclarées dans le `AndroidManifest.xml` de l'application, si chacune est accordée ou refusée, et le type de permission (`dangerous`, `normal`, `signature` ou `unknown`).

Utile pour déboguer les problèmes liés aux permissions sans avoir à lire le bruit du logcat.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Nom du package, par ex. `com.example.app` |
| serial | string |  | Numéro de série de l'appareil (optionnel, utilise le premier appareil si omis) |
<!-- TOOL_PARAMETERS_END -->

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
