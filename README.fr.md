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

**Backend 100% Rust.** Chaque outil est une structure implémentant le trait `McpTool` (voir `crates/mcp-server/src/tools/mcp_tool.rs`), suivant la convention : **une structure = un fichier**, le nom du fichier = le nom de l'outil (snake_case), par ex. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # Trait commun
├── registry.rs           # Enregistrement centralisé de tous les outils
├── adb/                  # 22 outils ADB
├── ui/                   # 32 outils UI
└── pw/                   # 28 outils Playwright/WebView
```

Le binaire du serveur (`android-mcp-server`) démarre simultanément le transport stdio MCP (pour les agents IA) et un serveur HTTP d'interface d'administration (axum + Socket.io).

### Interface d'administration et i18n

L'interface web (panneau d'administration) se trouve dans `ui/src/`. Il s'agit d'un frontend React 19 servi par le serveur HTTP Rust.

```
ui/src/
├── App.tsx               # Composant racine — relie les hooks et composants
├── types.ts              # Types partagés (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internationalisation (12 langues)
│   ├── index.ts          #   Agrégateur de bundles, t(), detectLocale()
│   ├── types.ts          #   Types Locale, LocaleOption
│   └── ui/               #   Chaînes UI (~160 clés × 12 langues, en = source de vérité)
├── hooks/                # Hooks React (chaque état/logique dans un fichier séparé)
├── components/           # Composants UI (un fichier = un composant)
└── utils/                # Fonctions utilitaires pures (sans dépendance React)
```

### Application desktop Tauri

Le panneau d'administration s'exécute dans une application desktop **Tauri** (remplace l'ancienne application Electron). L'application Tauri démarre le serveur HTTP dans une tâche en arrière-plan et ouvre une fenêtre WebView. Les clients IA lancent directement le binaire `android-mcp-server` pour le transport stdio.

## Build

```
npm run build         # vite build (UI) + biome:check (lint) + trivy:scan (barrières bloquantes)
npm run build:ui      # construire uniquement le bundle de l'UI d'administration
npm run build:rust    # cargo build --release -p mcp-server (backend Rust)
npm run build:tauri   # cargo build --release -p android-ui-mcp-server-app (application Tauri)
npm run dev           # exécuter le serveur en mode dev (cargo run -p mcp-server)
npm start             # identique à dev (cargo run -p mcp-server)
```

## Tests

```
cargo test -p mcp-server    # tests unitaires Rust
cargo test -p mcp-common    # tests de la crate partagée
cargo clippy -p mcp-server  # lint (barrières pedantic/nursery)
```

Voir [AGENTS.md](AGENTS.md) pour plus de détails.

## Sécurité (scan CVE Trivy)

Le projet utilise [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) pour exécuter le scanner de vulnérabilités [Trivy](https://aquasecurity.github.io/trivy/) d'Aqua Security. `trivy-scan` télécharge le binaire Trivy officiel pour votre OS/CPU lors de la première utilisation, vérifie sa somme de contrôle SHA-256 et le met en cache dans votre répertoire de cache utilisateur. Aucune installation manuelle n'est requise.

```
npm run trivy:scan  # scan HIGH/CRITICAL (sortie tableau); configuré via trivy.yaml
```

En CI (`.github/workflows/ci.yml`), le job `test` exécute le build Wireit complet incluant `trivy:scan` comme barrière bloquante, plus `cargo check` et `cargo clippy`. Un job `security-reports` distinct génère des rapports JSON + HTML en tant qu'artefacts.

## Bibliothèques et outils

Le projet est construit sur une chaîne d'outils moderne. Bibliothèques et outils clés :

| Outil | Version | Rôle |
|------|---------|------|
| [Rust](https://www.rust-lang.org/) | stable | Serveur backend (82 outils MCP, HTTP, stdio, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | UI frontend uniquement (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler de l'UI d'administration |
| [Biome](https://biomejs.dev/) | 2.x | Lint + formatage (remplace ESLint/Prettier, règles `all` + nursery) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Orchestrateur de build avec cache (connecte les étapes de `npm run build`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Scan CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Shell desktop pour le tableau de bord d'administration (remplace Electron) |

Les étapes du build (`vite`, `biome:check`, `trivy:scan`) sont connectées via Wireit et exécutées en un seul `npm run build` avec cache. Rust est vérifié via `cargo check` et `cargo clippy`.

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
