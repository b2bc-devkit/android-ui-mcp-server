# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | **[日本語](README.ja.md)** | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

<p align="center">
  <img src="assets/logo.jpeg" alt="Android UI MCP Server logo" width="360">
</p>

ADBとUIAutomator2を介してAndroidデバイスを自動化するためのAndroid MCPサーバー。

4つのカテゴリで**83のMCPツール**を提供します：

| カテゴリ | プレフィックス | 数 | 説明 |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | ADBを介したデバイス通信（shell、install、screenshot、logcat、ポートフォワーディング、WiFiなど） |
| UI | `ui_*` | 32 | UIAutomator2を介したUI自動化（click、swipe、getTree、OCR、画像マッチング、クリップボードなど） |
| Playwright | `pw_*` | 28 | Chrome DevTools Protocolを介したWebView自動化（click、eval、Reactツリー、scrollなど） |
| Diagnostics | `diag_*` | 1 | MCPサーバーの自己診断（サーバー自身の内部ログの読み取り —— 「診断」パネルと同じストリーム） |

## アーキテクチャ

**100% Rustバックエンド。** 各ツールは`McpTool`トレイトを実装する構造体です（`crates/mcp-server/src/tools/registry.rs`を参照）。規約：**1構造体 = 1ファイル**、ファイル名 = ツール名（snake_case）、例：`click.rs` → `ui_click`。

```
crates/mcp-server/src/tools/
├── registry.rs           # 全ツールの中央登録
├── adb/                  # 22のADBツール
├── ui/                   # 32のUIツール
└── pw/                   # 28のPlaywright/WebViewツール
```

アプリケーションは**ネイティブTauri v2デスクトップアプリ**です — MCPリスナー、ADB、エミュレータキャッシュ、scrcpy、診断、ツールレジストリなど、すべてのバックエンド状態を所有する単一プロセスです。AIクライアントは`android-mcp-proxy`の小さなバイナリを起動し、stdio ↔ 認証済みlocalhost TCPをTauriホストにブリッジします。ReactフロントエンドはTauriのネイティブIPC（`invoke` + `Channel<UiEvent>`）を介してのみバックエンドと通信します — HTTPサーバーなし、Socket.IOなし、ブラウザWebSocketなし。

### 管理UIとi18n

Webインターフェース（管理パネル）は`ui/src/`にあります。TauriのWebViewによって読み込まれ、ネイティブIPCを介してRustバックエンドと通信するReact 19フロントエンドです。

```
ui/src/
├── App.tsx               # ルートコンポーネント — フックとコンポーネントを接続
├── nativeClient.ts       # @tauri-apps/apiの単一インポートポイント (invoke + Channel)
├── types.ts              # 共有型（Snapshot、ActiveSession、SetupPhase、…）
├── i18n/                 # 国際化（12言語）
│   ├── index.ts          #   バンドルアグリゲータ、t()、detectLocale()
│   ├── types.ts          #   Locale、LocaleOption型
│   └── ui/               #   UI文字列（約430キー × 12言語、en = 真の情報源）
├── hooks/                # Reactフック（各状態/ロジックは個別ファイル）
│   └── useUiEvents.ts      #   Channel<UiEvent> + ギャップ検出 → 再同期
├── components/           # UIコンポーネント（1ファイル = 1コンポーネント）
│   └── LivePreviewSection.tsx # ネイティブ Channel<Vec<u8>> ライブプレビュー (WebSocketなし)
└── utils/                # 純粋なヘルパー関数（React依存なし）
```

### Tauri Desktop App

管理パネルは**Tauri v2**デスクトップアプリで実行されます。Tauriアプリがバックエンドそのものです — MCP TCPリスナーを起動し、すべての共有状態（`AppRuntime`）を所有し、TauriのネイティブWebViewを介してReactフロントエンドを提供します。AIクライアントは`android-mcp-proxy`（小さなstdio ↔ TCPブリッジ）を起動し、認証済みlocalhost TCPを介してTauriアプリのMCPリスナーに接続します。詳細は[ARCHITECTURE.md](ARCHITECTURE.md)を参照してください。

## Tauri Desktop App

管理パネルは**Tauri v2**デスクトップアプリで実行されます。Tauriアプリがバックエンドそのものです — MCP TCPリスナーを起動し、すべての共有状態（`AppRuntime`）を所有し、TauriのネイティブWebViewを介してReactフロントエンドを提供します。AIクライアントは`android-mcp-proxy`（小さなstdio ↔ TCPブリッジ）を起動し、認証済みlocalhost TCPを介してTauriアプリのMCPリスナーに接続します。詳細は[ARCHITECTURE.md](ARCHITECTURE.md)を参照してください。

## インストール

### macOS（Homebrew）

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # オプション: ログイン時に自動起動
```

このformulaは、トレイアプリ`android-ui-mcp-server`とMCPブリッジ
`android-mcp-proxy`を、`.app`バンドルではなく単体のユニバーサルバイナリとして
インストールします。配布では意図的にcaskを避けています。Homebrewはcaskで
インストールされた実行ファイルにmacOSの隔離属性を伝播させるため、直接起動された
未署名バイナリ（AIクライアントが起動する`android-mcp-proxy`を含む）がハングする
原因となっていました。formulaでインストールされたバイナリには隔離属性が付きません。
廃止されたcaskから移行する場合は、まず
`brew uninstall --cask android-ui-mcp-server`を実行し、その後上記の手順で
formulaをインストールしてください。

**ローカルネットワークへのアクセス許可。** ワイヤレスデバッグにはLANへのアクセスが必要で、macOSはすべての接続（アプリが生成するADBサーバーによる接続を含む）をアプリの識別情報に紐付けます。バイナリはバンドル識別情報を実行ファイル内に埋め込んでいるため、初めてネットワークにアクセスしたときにmacOSは「ローカルネットワーク上のデバイスへのアクセスを求めています」というプロンプトを表示できます。一度承認すれば、許可はバンドル識別子に紐付けられパッケージマネージャーによるアップグレード後も存続します。プロンプトを閉じたり拒否したりした場合、ペアリングと接続は「No route to host」で静かに失敗します — システム設定 → プライバシーとセキュリティ → ローカルネットワークでアプリを再度有効にしてください。

### Windows（Scoop）

```powershell
scoop bucket add b2bc https://github.com/b2bc-devkit/scoop-bucket
scoop install android-ui-mcp-server
```

このパッケージは`android-ui-mcp-server.exe`と`android-mcp-proxy.exe`を
同じ場所にインストールし、トレイアプリのスタートメニューのショートカットを作成します。
WebView2 Runtimeが必要ですが、これはWindows 11および最新の更新を適用した
ほとんどのWindows 10システムにプリインストールされています。
MCP クライアントの最初の接続時に、トレイアプリがまだ実行されていなければ自動的に起動します。スタートメニューのショートカットは、ダッシュボードを手動で開く場合にだけ必要です。
このパッケージは [scoop.sh](https://scoop.sh/#/apps?q=android-ui-mcp-server&o=false) にインデックスされています。

### Linux （Homebrew）

```sh
brew tap b2bc-devkit/tap
brew install b2bc-devkit/tap/android-ui-mcp-server
brew services start android-ui-mcp-server   # オプション: ログイン時に自動起動
```

同じHomebrew formulaがmacOSとLinuxの両方に対応します。バイナリはシステムの
GTK/WebKitライブラリにリンクするため、先にディストリビューションのパッケージ
マネージャーでインストールしてください — Debian/Ubuntu:
`sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1`、Fedora:
`sudo dnf install webkit2gtk4.1 libayatana-appindicator-gtk3`。Linuxでは
`brew services`がsystemdユーザーユニットを登録します。

## 更新とアンインストール

このアプリは、インストールに使用したパッケージマネージャーを通じて最新状態を保ちます。
上部バーにはインストール済みバージョンが小さなチップとして表示され、カーソルを
合わせると更新の詳細が表示されます。新しいリリースが公開されると、アプリは
バックグラウンドでダウンロードとステージングを行い、チップは
**再起動して更新**ボタンに変わります。

- **macOS/Linux:** 更新チェックはHomebrew tapを更新し、アプリが動作し続けている間に
  `brew upgrade`を実行するため、再起動するとすぐに新しいバージョンを利用できます。
- **Windows:** Scoopはプロセスがまだ実行されているアプリケーションのアップグレードを
  拒否するため、アップグレードはアプリの再起動中に独立したヘルパープロセスによって
  適用されます — 更新後の初回起動は少し時間がかかることがあります。

同じポップオーバーには**アンインストール**もあり、実行前に確認が表示されます。
アプリが終了すると、独立したヘルパープロセスがアプリを完全に削除します。macOSでは、
終了しようとするアプリをサービスマネージャー(launchd/systemd)が再起動できないように、まずHomebrewサービスを
停止してからformulaをアンインストールします。Windowsでは、アプリの終了を待ち、
残っている`android-mcp-proxy`プロセスを終了して、`scoop uninstall`を実行します。
macOSとWindowsの両方で、アプリケーションデータディレクトリも削除されます。
他のアプリケーション（MCPクライアント）が`android-mcp-proxy`向けに作成した
設定エントリは、それらのアプリケーションに属するため、そのまま残されます。

## 永続 UiAutomator2 サーバー

接続された各デバイスに対して、バックエンドはインストルメンテーション下で永続的な [appium-uiautomator2-server](https://github.com/appium/appium-uiautomator2-server)（v10.6.6）を稼働させ続けます。`ui_*` ツール（UI ツリー、タップ/スワイプ操作、スクリーンショット）はサーバー稼働中はそれで処理され、それ以外の場合は通常の `adb shell` コマンドへ透過的にフォールバックします。

- 2 つのサーバー APK は GitHub Releases から `~/.android-mcp-server/` へ一度だけダウンロードされ、固定された SHA-256 ダイジェスト（scrcpy サーバー JAR と同様）で検証され、未導入または古い場合のみインストールされます。
- デバイスごとの状態（`stopped / installing / starting / running / error / disabled`）、サーバーバージョン、ローカルフォワードポートは管理 UI に表示されます — **接続されたデバイス** ヘッダーのウィジェット（ADB・scrcpy ウィジェットの隣）および各セッションの詳細に。
- この機能は実行時に切り替え（ウィジェットポップオーバーのグローバルスイッチ / デバイスごとの再起動）でき、起動時に `ANDROID_MCP_DISABLE_UIAUTOMATOR_SERVER=1` で無効化も可能です。

## ライブプレビュー（scrcpy）

管理 UI は scrcpy v3.1 プロトコルでデバイス画面をミラーリングできます。サーバー JAR はセッションごとにプッシュされ、ADB reverse トンネル経由で H.264（最大 768 px / 30 fps / 4 Mbps）をストリーミングし、フロントエンドで WebCodecs（`@yume-chan/scrcpy-decoder-webcodecs`）によりデコードされます。タッチ入力は scrcpy コントロールソケット経由でデバイスへ送り返されます。デバイスごとのストリーミング状態は **接続されたデバイス** ヘッダーの scrcpy ウィジェットに表示されます。

## ビルド

すべてのビルドおよび品質ゲートは[Wireit](https://github.com/google/wireit)（Googleのインクリメンタルビルドオーケストレーター）を通じて接続されており、コンテンツハッシュキャッシュを備えています — `npm run build`を再実行すると、入力が変更されていないステップはスキップされます。

```
npm run verify             # FULL verification (Wireit-cached):
                            #   quality gates (build) + release builds (rust, tauri)
npm run build              # quality gates only:
                            #   vite build (UI) + lint:check + trivy:scan
                            #   + cargo:fmt + cargo:clippy + cargo:deny + cargo:machete
npm run build:ui           # only build the admin UI bundle (vite)
npm run build:rust         # cargo build --release -p mcp-server -p android-mcp-proxy (Rust backend)
npm run build:tauri        # cargo build --release -p android-ui-mcp-server-app (Tauri app)
npm start                  # build + run Tauri app in release mode (cargo run --release -p android-ui-mcp-server-app)
```

### Rust品質・プロファイリング・分析ゲート

```
npm run setup:rust-tools   # cross-platform bootstrap — installs all tools below
                            # (cargo-deny, cargo-machete, cargo-dylint, dylint-link,
                            #  cargo-flamegraph, samply, nightly toolchains for dylint/miri)

# Blocking gates (run by `npm run build` via Wireit):
npm run cargo:fmt          # cargo fmt --check (formatting)
npm run cargo:clippy       # cargo clippy --workspace --all-targets -- -D warnings
npm run cargo:deny         # cargo deny check (advisories, bans, licenses, sources)
npm run cargo:machete      # cargo machete (unused dependencies)

# Nightly-only gates (separate rust-analysis.yml CI workflow):
npm run cargo:dylint       # company custom lints (nightly-2026-10-15)
npm run cargo:miri         # memory-safety / UB detection (nightly)
npm run cargo:nightly      # both: cargo:dylint + cargo:miri (Wireit-cached)

# Benchmarks (on demand):
npm run bench              # criterion CPU benchmarks
npm run bench:callgrind    # gungraun (Callgrind) instruction-count benchmarks

# Profiling (on demand):
npm run profile:flamegraph # CPU flamegraph
npm run profile:samply     # CPU sampling profiler
npm run profile:dhat       # heap profiling (feature dhat-heap)
```

## テスト

```
cargo test -p mcp-server    # Rust unit tests
npm run test:e2e            # build:rust (Wireit) + Playwright e2e tests
cargo run -p mcp-server --example uia2_live
                            # 接続されたデバイス/エミュレーター上での
                            # UiAutomator2 ライブ E2E 検証（第1引数は serial）
cargo run -p mcp-server --example wireless_pairing_live -- <pairing-ip:pairing-port> <pairing-code>
                            # 実機上での Wireless debugging ペアリングのライブ検証。
                            # 6桁コードのペアリングダイアログを開いた状態で実行
```

詳細は[AGENTS.md](AGENTS.md)を参照してください。

## セキュリティ（Trivy CVEスキャン）

このプロジェクトは [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) を使用して、Aqua Security の [Trivy](https://aquasecurity.github.io/trivy/) 脆弱性スキャナーを実行します。`trivy-scan` は初回使用時に、お使いの OS/CPU 用の公式 Trivy バイナリーをダウンロードし、SHA-256 チェックサムを検証して、ユーザーキャッシュディレクトリにキャッシュします。手動でのインストールは必要ありません。

```
npm run trivy:scan  # HIGH/CRITICAL scan (table output); configured via trivy.yaml
```

CI（`.github/workflows/ci.yml`）では、`test` ジョブが `trivy:scan` をブロッキングゲートとして含む完全な Wireit ビルドに加え、`cargo fmt --check`、`cargo Clippy`、`cargo deny check`、`cargo machete`、`cargo test` を実行します。別の `security-reports` ジョブが JSON + HTML レポートをアーティファクトとして生成します。

## ライブラリとツール

このプロジェクトは、モダンでCPU効率を意識したツールチェーンで構築されています。主なライブラリとツール：

| ツール | バージョン | 役割 |
|------|---------|------|
| [Rust](https://www.rust-lang.org/) | stable | バックエンド（83のMCPツール、Tauriホスト、プロキシ、scrcpy、OCR） |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | フロントエンドUIのみ（React 19 + Ant Design 6） |
| [Vite](https://vitejs.dev/) | 8.x | 管理UIバンドラー |
| [Oxlint](https://oxc.rs/) | 1.96 | Lint (replaces ESLint, Rust-based, `correctness` + `suspicious` + `perf` categories + `react-perf` plugin; `--deny-warnings` = warnings are blocking) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | キャッシュ付きビルドオーケストレーター（全`npm run build` / `verify`ステップを連結） |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVEスキャン（`@b2bc-devkit/trivy-scan`ラッパー） |
| [Tauri](https://tauri.app/) | 2.x | 管理ダッシュボードのデスクトップシェル（Electronの代替） |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | 0.20.x | 依存関係 / ライセンス / セキュリティ監査（Wireitゲート） |
| [cargo-machete](https://github.com/bnjbvr/cargo-machete) | 0.9.x | 未使用依存関係の検出（Wireitゲート） |
| [cargo-dylint](https://github.com/trailofbits/dylint) | 6.x | カスタム企業リント（`tools/dylint/company_lints`、nightly） |
| [cargo miri](https://github.com/rust-lang/miri) | — | `unsafe`コードのメモリ安全性 / UB検出（nightly） |
| [criterion](https://github.com/bheisler/criterion.rs) | 0.5.x | CPUベンチマーク + 回帰検出 |
| [gungraun](https://github.com/gungraun/gungraun) | 0.19.x | 命令数ベンチマーク（決定論的、ノイズなし） |
| [cargo-flamegraph](https://github.com/flamegraph-rs/flamegraph) | 0.6.x | CPUプロファイリング（フレームグラフ可視化） |
| [samply](https://github.com/mstange/samply) | 0.13.x | CPUサンプリングプロファイラー |
| [dhat](https://github.com/nnethercote/dhat-rs) | 0.3.x | ヒーププロファイリング + 割り当てサイト分析 |


## 起動時WiFiセットアップ

- インタラクティブなWiFiセットアップウィザードは管理ダッシュボードUIで利用できます(Tauri app)。
- ペアリングと接続はウィザードUIから行います — 環境変数は不要です。

詳細は[WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md)を参照してください。

## デバイス選択（`serial`）

デバイス上でコマンドを実行するツールは、オプションの`serial`フィールドをサポートしています。

### 動作

- `serial`を指定した場合 → コマンドは指定されたデバイスを対象とします、
- `serial`を省略し、`device`がちょうど1つの場合 → サーバーが自動的に選択します、
- `serial`を省略し、`device`が複数ある場合 → サーバーはシリアルのリストと例を含む明確なエラーを返します。

エラーの例：

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.100:5555" }`

## `adb_run_as_shell`

`run-as`を介してアプリケーションのUIDコンテキストでコマンドを実行します。

### パラメータ

- `packageName`（必須） — 例：`com.example.myapp`
- `command`（必須） — `run-as`配下で実行されるシェルコマンド
- `serial`（オプション） — 対象デバイス

### 使用例

```json
{
	"packageName": "com.example.myapp",
	"serial": "192.168.1.100:5555",
	"command": "ls /data/user/0/com.example.myapp/files"
}
```

### `run-as`の要件

- アプリがインストールされていること、
- アプリが`run-as`をサポートしていること（デバッグ可能）、
- コマンドは`sh -c`経由で実行されます（リダイレクト、`;`、`|`などをサポート）。

## WebViewおよびPlaywright/Reactツール（`pw_*`）

WebView用のPlaywright/ReactツールはアクティブなCDP接続上で動作します。

### 接続処理

- アクティブな接続がなく、ちょうど**1**つのWebViewが検出された場合 → 接続が自動的に確立されます、
- **複数**のWebViewが検出された場合 → `packageName`を指定する必要があります（すべての`pw_*`ツールで動作、例：`pw_getReactTree`、`pw_click`）、または`connect`コマンドで手動で`ui_webview`を使用します、
- WebViewが検出されない場合 → WebView画面が表示されており、`webContentsDebuggingEnabled=true`であることを確認してください。

### 並列`pw_*`呼び出し

- `pw_*`リクエストは並列呼び出し時のRPC競合を避けるため、コントローラセッションごとに直列化されます（例：`pw_eval` + `pw_getReactTree`）。

### スモークシナリオ（WebView + `pw_*`）

以下のシーケンスで、CDPチャネルと`pw_*`ツールが正しく動作することを素早く確認できます。

1) 利用可能なWebViewの一覧表示

```json
{
	"command": "list"
}
```

2) （オプション）複数のWebViewが存在する場合の明示的接続

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) WebView内でのシンプルなJSテスト

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) Reactツリーテスト

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

注意：`pw_getReactTree`には高速なプレフライトが追加されました。現在のWebViewにReactフック（`__REACT_DEVTOOLS_GLOBAL_HOOK__`）がない場合、ツールは完全なRPCタイムアウトを待たずに、即座に空の構造と`warning`を返します。

期待される結果：
- `Not connected to any WebView`エラーが発生しない、
- `pw_eval`の正しいレスポンス、
- ツリーが返される（または画面がReactアプリでない場合は制御されたメッセージ）。

`connect`失敗時、レスポンスには以下が含まれるようになりました：
- 特定の理由を含む`error`（`Reason: ...`）、
- `details`（`packageName`、`socketName`、診断ヒントを含む）。

## ツールドキュメント

各ツールの詳細ドキュメント（パラメータ、例）はコンパイル時にバイナリに直接埋め込まれます（`src-tauri/src/embedded.rs`の`include_dir!` / `include_str!`）。ソースファイルは`docs/tools/`にあり、12言語で利用できます：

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

ローカライズされたドキュメントが利用できない場合、ツールは自動的に英語にフォールバックします。

## CI

`.github/workflows/ci.yml`は`main`へのpush/PRに対してパスフィルター付きで実行され、手動でもトリガーできます：
- **`test`ジョブ** — `ubuntu-latest`：`npm ci`、`npm run build`（Wireit品質ゲート）、`cargo fmt --check`、`cargo clippy`、`cargo deny check`、`cargo machete`、およびインストルメンテーションを有効にした1回の`cargo nextest`実行（この実行はテストゲートと100%の行カバレッジゲートの両方を兼ねます）。`macos-latest`はバージョンタグの実行でマトリックスに加わります
- **`test-windows`ジョブ** — `windows-2025-vs2026`：同じゲート。差分がWindowsに影響する可能性がない場合（`src-tauri/`、Cargo、ワークフローのいずれにも変更がない場合）はスキップされます
- **`security-reports`ジョブ** — `ubuntu-latest`：ブロッキングTrivy CVEゲートに加え、JSON + HTMLレポートをアーティファクトとして生成します

いずれかの重いジョブが失敗すると実行全体がキャンセルされ、並行する他のジョブは無駄な実行時間を費やし続けるのではなく直ちに停止します。
