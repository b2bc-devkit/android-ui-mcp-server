# ui_webview

Interagir avec le contenu WebView en utilisant le protocole Chrome DevTools (CDP).

## Description

Fournit une interface multi-commandes pour automatiser le contenu web à l'intérieur des WebViews Android. Prend en charge la connexion à un WebView spécifique par nom de package, l'exécution de JavaScript, l'interrogation d'éléments DOM, la navigation, la prise de captures d'écran et la lecture des journaux de console.

Cet outil permet l'automatisation de contenu web qui n'est pas accessible via UIAutomator standard, y compris les applications hybrides, les navigateurs intégrés, React Native, Cordova et autres frameworks d'interface web.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| command | string | ✓ | L'une des commandes suivantes : `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog` |
| limit | number |  | Nombre de lignes de journal récentes pour `getConsoleLog` |
| packageName | string |  | Nom du package pour `connect`. Si omis, le premier WebView disponible est connecté automatiquement |
| script | string |  | Code JavaScript pour `evaluate` |
| selector | string |  | Sélecteur CSS pour `querySelector` / `click` |
| serial | string |  | Numéro de série de l'appareil (facultatif) |
| text | string |  | Texte pour `type` / `findByText` |
| url | string |  | URL pour `navigate` |
<!-- TOOL_PARAMETERS_END -->

## Commandes

| Commande | Description |
|---------|-------------|
| `list` | Lister tous les WebViews disponibles pour le débogage |
| `connect` | Se connecter à un WebView spécifique (par nom de package) |
| `disconnect` | Se déconnecter du WebView actuel |
| `querySelector` | Trouver un élément par sélecteur CSS |
| `click` | Cliquer sur un élément par sélecteur CSS |
| `type` | Saisir du texte dans l'élément ayant le focus |
| `evaluate` | Exécuter du JavaScript et renvoyer le résultat |
| `getText` | Obtenir tout le contenu textuel de la page |
| `findByText` | Trouver les éléments contenant un texte spécifique |
| `screenshot` | Prendre une capture d'écran du contenu WebView |
| `getSource` | Obtenir le code source HTML complet de la page |
| `navigate` | Naviguer vers une URL |
| `getConsoleLog` | Obtenir les entrées de journal de console capturées |
| `clearConsoleLog` | Effacer le tampon du journal de console |

## Exemples

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
