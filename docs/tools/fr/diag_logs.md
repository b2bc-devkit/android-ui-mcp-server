# diag_logs

Lit les journaux de diagnostic internes du serveur MCP — le même flux que celui affiché dans le panneau Diagnostics de l'interface d'administration.

## Description

Renvoie les lignes récentes du tampon circulaire interne du serveur (1000 lignes maximum sont conservées). Il s'agit de la sortie d'exécution propre au serveur : appairage sans fil et découverte mDNS, santé et redémarrages du serveur adb, cycle de vie de la prévisualisation scrcpy et d'UIAutomator2, suivi des émulateurs, connexions des clients MCP et traçage des appels d'outils.

Utilisez cet outil pour diagnostiquer le serveur lui-même — pourquoi un appairage a échoué, si un appareil a été découvert, ce qui s'est passé lors d'un appel d'outil. Pour les journaux **de l'appareil Android**, utilisez plutôt `adb_logcat` ou `adb_app_logs`.

Chaque ligne est auto-descriptive sous la forme `[<horodatage rfc3339>] [<NIVEAU>] <message>`, où le texte du message commence généralement par une étiquette de composant entre crochets comme `[ADB]`, `[DAEMON]`, `[SCRCPY]`, `[UIA2]`, `[EMULATOR]`, `[NET]` ou `[MCP]`. Quelques lignes de statut (progression de l'assistant, échos de terminal) n'ont pas de préfixe horodatage/niveau et sont traitées comme niveau `info` avec le composant `other`.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| component | string |  | Filtre d'étiquette de composant canonique (minuscules, p. ex. `adb`, `daemon`, `scrcpy`, `uia2`, `emulator`, `net`, `diagnostics` ; utilisez `other` pour les lignes sans étiquette) |
| count | number |  | Nombre de lignes correspondantes les plus récentes à renvoyer (max 1000) |
| level | string |  | Sévérité minimale : `trace`, `debug`, `info`, `warn` ou `error`. `warn` renvoie avertissements et erreurs ; `error` uniquement les erreurs |
| search | string |  | Filtre de sous-chaîne insensible à la casse sur la ligne brute (p. ex. un numéro de série d'appareil, un endpoint IP, `track-devices`) |
<!-- TOOL_PARAMETERS_END -->

## Champs du résultat

| Champ | Description |
|-------|-------------|
| lines | Les lignes de journal correspondantes, de la plus ancienne à la plus récente |
| count | Nombre de lignes renvoyées |
| matched | Nombre total de lignes correspondant aux filtres avant troncature à `count` |
| bufferLines | Nombre total de lignes actuellement conservées dans le tampon du serveur |
| components | Liste triée des étiquettes de composants présentes dans le tampon — aide à la découverte pour le filtre `component` |

## Exemples

```json
{ "count": 200, "level": "warn" }
```

```json
{ "component": "adb", "level": "error", "count": 50 }
```

```json
{ "search": "emulator-5554", "count": 100 }
```
