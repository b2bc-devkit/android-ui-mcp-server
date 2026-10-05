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

L'application est une **application de bureau native Tauri v2** — un seul processus qui possède tout l'état du backend (listener MCP, ADB, cache de l'émulateur, scrcpy, diagnostics, registre des outils). Les clients IA lancent un petit binaire `android-mcp-proxy` qui relie stdio ↔ TCP localhost authentifié à l'hôte Tauri. Le frontend React communique avec le backend exclusivement via l'IPC native de Tauri (`invoke` + `Channel<UiEvent>`) — pas de serveur HTTP, pas de Socket.IO, pas de WebSocket navigateur.

### Interface d'administration et i18n

L'interface web (panneau d'administration) se trouve dans `ui/src/`. Il s'agit d'un frontend React 19 chargé par le WebView de Tauri et communiquant avec le backend Rust via l'IPC native.

```
ui/src/
├── App.tsx               # Composant racine — relie les hooks et composants
├── nativeClient.ts       # Single import point for @tauri-apps/api (invoke + Channel)
├── types.ts              # Types partagés (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internationalisation (12 langues)
│   ├── index.ts          #   Agrégateur de bundles, t(), detectLocale()
│   ├── types.ts          #   Types Locale, LocaleOption
│   └── ui/               #   Chaînes UI (~300 clés × 12 langues, en = source de vérité)
├── hooks/                # Hooks React (chaque état/logique dans un fichier séparé)
│   └── useUiEvents.ts      #   Subscribes to Channel<UiEvent> + gap detection → resync
├── components/           # Composants UI (un fichier = un composant)
│   └── LivePreviewSection.tsx # Native Channel<Vec<u8>> live preview (no WebSocket)
└── utils/                # Fonctions utilitaires pures (sans dépendance React)
```

### Application desktop Tauri

Le panneau d'administration s'exécute dans une application de bureau **Tauri v2**. L'application Tauri EST le backend — elle démarre le listener TCP MCP, possède tout l'état partagé (`AppRuntime`) et sert le frontend React via le WebView natif de Tauri. Les clients IA lancent `android-mcp-proxy` (un petit pont stdio ↔ TCP) qui se connecte au listener MCP de l'application Tauri via TCP localhost authentifié. Voir [ARCHITECTURE.md](ARCHITECTURE.md) pour les détails.

## Serveur UiAutomator2 persistant

Pour chaque appareil connecté, le backend maintient un [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server) (v10.6.6) persistant sous instrumentation. Les outils `ui_*` (arbre UI, actions tap/swipe, captures d'écran) sont servis par celui-ci tant qu'il fonctionne et retombent de façon transparente sur de simples commandes `adb shell` sinon.

- Les deux APK du serveur sont téléchargés une seule fois depuis GitHub Releases vers `~/.android-mcp-server/`, vérifiés par des empreintes SHA-256 épinglées (comme le JAR du serveur scrcpy) et installés uniquement s'ils sont absents ou obsolètes.
- L'état par appareil (`stopped / installing / starting / running / error / disabled`), la version du serveur et le port local de forward sont affichés dans l'UI d'administration — dans les widgets de l'en-tête **Appareils connectés** (à côté des widgets ADB et scrcpy) et dans les détails de chaque session.
- La fonctionnalité peut être basculée à l'exécution (interrupteur global / redémarrage par appareil dans le popover du widget) ou désactivée au démarrage via `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1`.

## Aperçu en direct (scrcpy)

L'UI d'administration peut refléter l'écran d'un appareil avec le protocole scrcpy v3.1 : le JAR du serveur est poussé par session et diffuse du H.264 (jusqu'à 768 px / 30 ips / 4 Mbit/s) via un tunnel ADB reverse, décodé dans le frontend avec WebCodecs (`@yume-chan/scrcpy-decoder-webcodecs`). Les entrées tactiles sont réinjectées via le socket de contrôle scrcpy. L'état de diffusion par appareil est affiché dans le widget scrcpy de l'en-tête **Appareils connectés**.

## Build

Toutes les barrières de build et de qualité sont connectées via [Wireit](https://github.com/google/wireit) (l'orchestrateur de build incrémental de Google) avec un cache basé sur le hachage de contenu — relancer `npm run build` ignore toute étape dont les entrées n'ont pas changé.

```
npm run verify             # VÉRIFICATION COMPLÈTE (cache Wireit) :
                            #   barrières de qualité (build) + builds release (rust, tauri, installer)
npm run build              # barrières de qualité uniquement :
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # construire uniquement le bundle de l'UI d'administration (vite)
npm run build:rust         # cargo build --release -p mcp-server (backend Rust)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (application Tauri)
npm run build:installer    # cargo build --release --manifest-path installer/src-tauri (installateur)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### Gates de qualité, profilage et analyse Rust

```
npm run setup:rust-tools   # amorçage multiplateforme — installe tous les outils ci-dessous
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, toolchains nightly pour dylint/miri)

# Barrières bloquantes (exécutées par `npm run build` via Wireit) :
npm run cargo:fmt          # cargo fmt --check (formatage)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (avertissements, interdictions, licences, sources)
npm run cargo:machete      # cargo machete (dépendances inutilisées)

# Barrières nightly uniquement (workflow CI rust-analysis.yml distinct) :
npm run cargo:dylint       # lints personnalisés d'entreprise (nightly-2026-04-16)
npm run cargo:miri         # détection de sécurité mémoire / UB (nightly)
npm run cargo:nightly      # les deux : cargo:dylint + cargo:miri (cache Wireit)

# Benchmarks (à la demande) :
npm run bench              # benchmarks CPU criterion
npm run bench:callgrind    # benchmarks de comptage d'instructions gungraun (Callgrind)

# Profilage (à la demande) :
npm run profile:flamegraph # flamegraph CPU
npm run profile:samply     # profileur d'échantillonnage CPU
npm run profile:dhat       # profilage du tas (feature dhat-heap)
```

## Tests

```
cargo test -p mcp-server    # tests unitaires Rust
cargo test -p mcp-common    # tests de la crate partagée
npm run test:e2e            # build:rust (Wireit) + tests e2e Playwright
cargo run -p mcp-server --example uia2_live
                            # vérification UiAutomator2 de bout en bout en direct sur un
                            # appareil/émulateur connecté (serial en premier argument)
```

Voir [AGENTS.md](AGENTS.md) pour plus de détails.

## Sécurité (scan CVE Trivy)

Le projet utilise [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) pour exécuter le scanner de vulnérabilités [Trivy](https://aquasecurity.github.io/trivy/) d'Aqua Security. `trivy-scan` télécharge le binaire Trivy officiel pour votre OS/CPU lors de la première utilisation, vérifie sa somme de contrôle SHA-256 et le met en cache dans votre répertoire de cache utilisateur. Aucune installation manuelle n'est requise.

```
npm run trivy:scan  # scan HIGH/CRITICAL (sortie tableau); configuré via trivy.yaml
```

En CI (`.github/workflows/ci.yml`), le job `test` exécute le build Wireit complet incluant `trivy:scan` comme barrière bloquante, plus `cargo fmt --check`, `cargo clippy`, `cargo deny check`, `cargo machete` et `cargo test`. Un job `security-reports` distinct génère des rapports JSON + HTML en tant qu'artefacts.

## Bibliothèques et outils

Le projet est construit sur une chaîne d'outils moderne, consciente du CPU. Bibliothèques et outils clés :

| Outil | Version | Rôle |
|------|---------|------|
| [Rust](https://www.rust-lang.org/) | stable | Backend (82 outils MCP, hôte Tauri, proxy, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | UI frontend uniquement (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Bundler de l'UI d'administration |
| [Oxlint](https://oxc.rs/) | 1.83 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Orchestrateur de build avec cache (connecte toutes les étapes `npm run build` / `verify`) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | Scan CVE HIGH/CRITICAL (wrapper `@b2bc-devkit/trivy-scan`) |
| [Tauri](https://tauri.app/) | 2.x | Shell desktop pour le tableau de bord d'administration (remplace Electron) |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | Audit de dépendances / licences / sécurité (barrière Wireit) |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | Détection de dépendances inutilisées (barrière Wireit) |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | Lints personnalisés d'entreprise (`tools/dylint/company_lints`, nightly) |
| [cargo miri](https://github.com/rust-lang/miri) | — | Détection de sécurité mémoire / UB pour le code `unsafe` (nightly) |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | Benchmarks CPU + détection de régressions |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | Benchmarks de comptage d'instructions (déterministes, sans bruit) |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | Profilage CPU (visualisation flamegraph) |
| [samply](https://github.com/mstange/samply) | 0.13.x | Profileur d'échantillonnage CPU |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | Profilage du tas + analyse des sites d'allocation |

Toutes les étapes du build (`vite`, `lint:check`, `trivy:scan`, `cargo:fmt`, `cargo:clippy`, `cargo:deny`, `cargo:machete`) et les builds release (`build:rust`, `build:tauri`, `build:installer`) sont connectées via Wireit et exécutées en un seul `npm run build` / `npm run verify` avec cache basé sur le hachage de contenu. L'analyse nightly uniquement (dylint, miri) s'exécute dans un workflow CI `rust-analysis.yml` distinct.

## Configuration WiFi au démarrage

- L'assistant interactif de configuration WiFi est disponible dans le tableau de bord d'administration (Tauri app).
- L'appairage et la connexion s'effectuent via l'assistant dans l'UI — aucune variable d'environnement requise.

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

La documentation détaillée de chaque outil (paramètres, exemples) est intégrée directement dans le binaire au moment de la compilation (`include_dir!` / `include_str!` dans `src-tauri/src/embedded.rs`). Les fichiers source se trouvent dans `docs/tools/` et sont disponibles en 12 langues :

- `docs/tools/en/` — English (source of truth, fallback)
- `docs/tools/ar/` — Arabic
- `docs/tools/de/` — German
- `docs/tools/es/` — Spanish
- `docs/tools/fr/` — French
- `docs/tools/hi/` — Hindi
- `docs/tools/ja/` — Japanese
- `docs/tools/ko/` — Korean
- `docs/tools/pl/` — Polish
- `docs/tools/pt/` — Portuguese
- `docs/tools/ru/` — Russian
- `docs/tools/zh/` — Chinese

Lorsqu'une documentation localisée n'est pas disponible, l'outil revient automatiquement à l'anglais.

## CI

`.github/workflows/ci.yml` s'exécute à chaque push/PR sur `main` :
- **Job `test`** — matrice `ubuntu-latest` + `macos-latest` : `npm ci`, `npm run build` (portes de qualité Wireit dont trivy-scan), `cargo fmt --check`, `cargo clippy`, `cargo deny check`, `cargo machete`, `cargo test --workspace`, `npm run test:unit:run`
- **Job `test-windows`** — `windows-2025-vs2026` : mêmes portes que ci-dessus
- **Job `security-reports`** — `ubuntu-latest` : génère les rapports Trivy JSON + HTML en tant qu'artefacts
