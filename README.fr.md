# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | **[Français](README.fr.md)** | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

Serveur MCP Android pour l'automatisation des appareils Android via ADB et UIAutomator2.

Il fournit **82 outils MCP** répartis en trois catégories :

| Catégorie | Préfixe | Nombre | Description |
|-----------|---------|--------|-------------|
| ADB | `adb_*` | 22 | Communication avec l'appareil via ADB (shell, installation, capture d'écran, logcat, redirection de port, WiFi, etc.) |
| UI | `ui_*` | 32 | Automatisation de l'interface utilisateur via UIAutomator2 (clic, balayage, getTree, OCR, correspondance d'image, presse-papiers, etc.) |
| Playwright | `pw_*` | 28 | Automatisation de WebView via le protocole Chrome DevTools (clic, eval, arbre React, défilement, etc.) |

## Architecture

Chaque outil est implémenté sous forme de classe implémentant l'interface `McpTool` (voir `src/tools/McpTool.ts`), suivant une convention de type Java : **une classe = un fichier**, le nom du fichier = le nom de la classe (PascalCase), par ex. `DevicesTool.ts` → `adb_devices`.

```
src/tools/
├── McpTool.ts            # Interface commune
├── registry.ts           # Enregistrement centralisé de tous les outils
├── invocationContext.ts  # Contexte AsyncLocalStorage pour la journalisation
├── toolProgress.ts       # Signalement de progression
├── adb/                  # 22 outils ADB
├── ui/                   # 32 outils UI
└── pw/                   # 28 outils Playwright/WebView
```

### Interface d'administration et i18n

L'interface web (panneau d'administration) se trouve dans `ui/src/`. Elle a été reconstruite sur une architecture React 19 modulaire — chaque composant, hook et utilitaire est un fichier séparé avec JSDoc.

```
ui/src/
├── App.tsx               # Composant racine — relie les hooks et composants (~600 lignes)
├── types.ts              # Types partagés (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internationalisation (12 langues)
│   ├── index.ts          #   Agrégateur de bundles, t(), detectLocale()
│   ├── types.ts          #   Types Locale, LocaleOption
│   └── ui/               #   Chaînes UI (~160 clés × 12 langues, en = source de vérité)
├── hooks/                # Hooks React (chaque état/logique dans un fichier séparé)
│   ├── useSocket.ts      #   Connexion Socket.io + événements diagnostic-snapshot/log
│   ├── useBootstrap.ts   #   Récupération /bootstrap initiale (TanStack Query)
│   ├── useWizard.ts      #   État de l'assistant + gestionnaires API (transport, appairage, connexion)
│   ├── useSessions.ts    #   Gestion des sessions (déconnexion, reconnexion, reconnexion rapide)
│   ├── useConsole.ts     #   Défilement automatique de la console + ref SimpleBar
│   ├── useConnectLookup.ts # Animation de fondu de l'alerte d'information connect-lookup
│   └── useTools.ts       #   Expansion des outils + récupération de la doc MD
├── components/           # Composants UI (un fichier = un composant)
│   ├── Header.tsx        #   En-tête (logo, ADB, langue, thème, épingle)
│   ├── InfoSection.tsx   #   Bannière d'état/information
│   ├── SessionsList.tsx  #   Sessions actives + reconnexion rapide
│   ├── Wizard.tsx        #   Assistant d'appairage en 4 étapes (USB/WiFi/QR/Manuel/Connexion)
│   ├── AgentsList.tsx    #   Agents IA avec badges
│   ├── ToolProgress.tsx  #   Historique des appels avec barres de progression
│   ├── ToolsList.tsx     #   Liste des outils avec doc MD et historique
│   └── Diagnostics.tsx   #   Panneau de diagnostic (console, phase, socket, journaux)
└── utils/                # Fonctions utilitaires pures (sans dépendance React)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

Le bundle anglais (`i18n/ui/en.ts`) est la source de vérité pour les clés UI — les autres langues héritent des clés manquantes depuis `en` à l'exécution. Les clés sont sûrs au niveau des types (`UiStrings = typeof en`), donc une faute de frappe dans une clé est détectée par `tsc` à la compilation.

### Electron

Le panneau d'administration s'exécute dans une application **Electron** dédiée (v43) au lieu du navigateur par défaut du système. Le serveur MCP est le processus principal — après le démarrage et la sélection d'un port HTTP, il lance le processus Electron comme un processus détaché (`stdio: 'ignore'`), qui lit le port depuis un fichier temporaire et charge `http://127.0.0.1:{port}/`. Cela permet de garder le stdio du serveur connecté à l'agent IA (protocole MCP), tandis qu'Electron s'exécute indépendamment en tant que fenêtre UI.

Lorsqu'Electron n'est pas disponible (par ex. CI, environnements headless), le serveur ouvre automatiquement le navigateur par défaut en solution de repli.

```
electron/
└── launcher.cjs        # Processus principal Electron — point d'entrée unique, démarre serveur + ouvre dashboard
```

## Build

```
npm run build         # vite build (UI) + tsc (serveur) + knip + trivy:scan (barrières bloquantes)
npm run build:ui      # construire uniquement le bundle de l'UI d'administration
npm run build:full    # build (identique à build, conservé pour la rétrocompatibilité)
npm run knip          # analyse de code mort autonome (knip)
npm run dev           # exécuter le serveur en mode dev (tsx, lance automatiquement Electron)
npm start             # exécuter le serveur compilé (node dist/index.js, lance automatiquement Electron)
npm run electron      # exécuter Electron seul (se connecte à un serveur déjà en cours d'exécution)
```

## Tests

```
npm test             # suite complète (vitest run) ; e2e ignoré sans MCP_TEST_SERIAL
npm run test:watch   # mode surveillance
npm run test:coverage
npm run test:emulator  # démarrer un émulateur AVD et exécuter tous les tests (e2e + agent de test)
npm run test:device    # sélectionner un appareil réel et exécuter tous les tests
```

Voir [AGENTS.md](AGENTS.md) pour plus de détails.

## Sécurité (scan CVE Trivy)

Le projet utilise [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) pour exécuter le scanner de vulnérabilités [Trivy](https://aquasecurity.github.io/trivy/) d'Aqua Security. `trivy-scan` télécharge le binaire Trivy officiel pour votre OS/CPU lors de la première utilisation, vérifie sa somme de contrôle SHA-256 et le met en cache dans votre répertoire de cache utilisateur. Aucune installation manuelle n'est requise.

Il existe une seule tâche `npm run trivy:scan`, configurée via `trivy.yaml`.

```
npm run trivy:scan  # scan HIGH/CRITICAL (sortie tableau); configuré via trivy.yaml
```

En CI (`.github/workflows/ci.yml`), le job `test` exécute le build Wireit complet incluant `trivy:scan` comme barrière bloquante, et un job `security-reports` distinct génère des rapports JSON + HTML en tant qu'artefacts.

## Analyse de code mort (Knip)

Le projet utilise [Knip](https://knip.dev/) pour détecter les fichiers, exports, dépendances et types inutilisés.
Knip est une **étape bloquante** dans `npm run build` (après `tsc`), donc tout code mort fera échouer le build
à la fois localement et en CI.

```
npm run knip              # scan autonome (code de sortie 1 si des problèmes sont trouvés)
npx knip --no-exit-code   # rapport sans code de sortie
```

La configuration se trouve dans `knip.json`. Points d'entrée : `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(knip détecte automatiquement `src/index.ts` et `ui/src/main.tsx` depuis `package.json`/`tsconfig.json`).

## Bibliothèques et outils

Le projet est construit sur une chaîne d'outils moderne et optimisée pour le CPU. Bibliothèques et outils clés :

| Outil | Version | Rôle |
|-------|---------|------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Serveur + UI typés (mode strict) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler du panneau d'administration (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | Runner de tests (unitaires + contrat + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + formatage (remplace ESLint/Prettier, règles `all` + nursery) |
| [Knip](https://knip.dev/) | 6.x | Analyse du code mort (étape de build bloquante) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Orchestrateur de build avec cache (connecte les étapes de `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Scan CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Electron](https://www.electronjs.org/) | 43.x | Shell desktop pour le panneau d'administration |

Toutes les étapes du build (`tsc`, `vite`, `knip`, `biome:check`, `trivy:scan`)
sont connectées via Wireit et exécutées en un seul `npm run build` avec cache et exécution parallèle.

## Configuration WiFi au démarrage

- Par défaut, l'assistant interactif de configuration WiFi **s'exécute toujours** au démarrage du MCP et ouvre l'UI Web dans un navigateur.
- Vous pouvez le désactiver explicitement avec `ADB_WIFI_STARTUP_PROMPT=0` (ou `false` / `no` / `off`).
- Lorsque l'assistant est désactivé (`ADB_WIFI_STARTUP_PROMPT=0`), le serveur peut utiliser les variables d'environnement (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) sans ouvrir l'UI.

Voir [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) pour plus de détails.

## Sélection de l'appareil (`serial`)

Les outils qui exécutent des commandes sur un appareil prennent en charge un champ `serial` facultatif.

### Comportement

- si vous fournissez `serial` → la commande cible l'appareil spécifié,
- si vous omettez `serial` et qu'il y a exactement 1 `device` → le serveur le sélectionne automatiquement,
- si vous omettez `serial` et qu'il y a plus d'1 `device` → le serveur renvoie une erreur claire avec une liste des numéros de série et un exemple.

Exemple d'erreur :

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

Exécute une commande dans le contexte UID de l'application via `run-as`.

### Paramètres

- `packageName` (requis) — par ex. `com.mparted`
- `command` (requis) — commande shell exécutée sous `run-as`
- `serial` (facultatif) — appareil cible

### Exemple d'utilisation

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
}
```

### Prérequis pour `run-as`

- l'application doit être installée,
- l'application doit prendre en charge `run-as` (déboguable),
- la commande est exécutée via `sh -c` (prend en charge les redirections, `;`, `|`, etc.).

## Outils WebView et Playwright/React (`pw_*`)

Les outils Playwright/React pour WebView opèrent sur une connexion CDP active.

### Gestion de la connexion

- s'il n'y a pas de connexion active et qu'exactement **1** WebView est détecté → la connexion est établie automatiquement,
- si **plus d'1** WebView est détecté → vous devez spécifier `packageName` (fonctionne dans tous les outils `pw_*`, par ex. `pw_getReactTree`, `pw_click`) ou utiliser manuellement `ui_webview` avec la commande `connect`,
- si aucun WebView n'est détecté → assurez-vous que l'écran WebView est visible et que `webContentsDebuggingEnabled=true`.

### Appels parallèles `pw_*`

- les requêtes `pw_*` sont sérialisées par session de contrôleur pour éviter les courses RPC lors d'appels parallèles (par ex. `pw_eval` + `pw_getReactTree`).
- Le temps d'attente du créneau de file d'attente peut être modifié via `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (par défaut `20000`).

### Scénario de validation (WebView + `pw_*`)

La séquence suivante permet de vérifier rapidement que le canal CDP et les outils `pw_*` fonctionnent correctement.

1) Lister les WebViews disponibles

```json
{
	"command": "list"
}
```

2) (Facultatif) connexion explicite lorsque plusieurs WebViews sont présents

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) Test JS simple dans le WebView

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) Test de l'arbre React

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Note : `pw_getReactTree` dispose désormais d'une vérification préalable rapide. Lorsque le WebView actuel n'a pas de hook React (`__REACT_DEVTOOLS_GLOBAL_HOOK__`), l'outil renvoie immédiatement une structure vide et un `warning` au lieu d'attendre le délai d'attente RPC complet.

Résultat attendu :
- aucune erreur `Not connected to any WebView`,
- une réponse correcte pour `pw_eval`,
- un arbre renvoyé (ou un message contrôlé si l'écran n'est pas une application React).

En cas d'échec de `connect`, la réponse inclut désormais :
- `error` avec la raison spécifique (`Reason: ...`),
- `details` (incluant `packageName`, `socketName`, une indication de diagnostic).

## Documentation des outils

La documentation détaillée de chaque outil (paramètres, exemples) se trouve dans le répertoire `docs/tools/` :

- `docs/tools/ar/` — documentation en arabe
- `docs/tools/de/` — documentation en allemand

## CI

`.github/workflows/ci.yml` s'exécute à chaque push/PR sur `main`, à la fois sur `ubuntu-latest` et `windows-latest` :
- `npm ci && npm run build && npm run test:coverage`
- Une tâche `security-scan` séparée exécute le scan CVE Trivy (HIGH/CRITICAL, `--ignore-unfixed`)
