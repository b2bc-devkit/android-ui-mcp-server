# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | [English](README.md) | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | **[日本語](README.ja.md)** | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

ADBとUIAutomator2を介してAndroidデバイスを自動化するためのAndroid MCPサーバー。

3つのカテゴリで**82のMCPツール**を提供します：

| カテゴリ | プレフィックス | 数 | 説明 |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | ADBを介したデバイス通信（shell、install、screenshot、logcat、ポートフォワーディング、WiFiなど） |
| UI | `ui_*` | 32 | UIAutomator2を介したUI自動化（click、swipe、getTree、OCR、画像マッチング、クリップボードなど） |
| Playwright | `pw_*` | 28 | Chrome DevTools Protocolを介したWebView自動化（click、eval、Reactツリー、scrollなど） |

## アーキテクチャ

**100% Rustバックエンド。** 各ツールは`McpTool`トレイトを実装する構造体です（`crates/mcp-server/src/tools/mcp_tool.rs`を参照）。規約：**1構造体 = 1ファイル**、ファイル名 = ツール名（snake_case）、例：`click.rs` → `ui_click`。

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # 共通トレイト
├── registry.rs           # 全ツールの中央登録
├── adb/                  # 22のADBツール
├── ui/                   # 32のUIツール
└── pw/                   # 28のPlaywright/WebViewツール
```

サーバーバイナリ（`android-mcp-server`）は、MCP stdioトランスポート（AIエージェント用）とHTTP管理UIサーバー（axum + Socket.io）を同時に起動します。

### 管理UIとi18n

Webインターフェース（管理パネル）は`ui/src/`にあります。Rust HTTPサーバーが提供するReact 19フロントエンドです。

```
ui/src/
├── App.tsx               # ルートコンポーネント — フックとコンポーネントを接続
├── types.ts              # 共有型（Snapshot、ActiveSession、SetupPhase、…）
├── i18n/                 # 国際化（12言語）
│   ├── index.ts          #   バンドルアグリゲータ、t()、detectLocale()
│   ├── types.ts          #   Locale、LocaleOption型
│   └── ui/               #   UI文字列（約160キー × 12言語、en = 真の情報源）
├── hooks/                # Reactフック（各状態/ロジックは個別ファイル）
├── components/           # UIコンポーネント（1ファイル = 1コンポーネント）
└── utils/                # 純粋なヘルパー関数（React依存なし）
```

### Tauriデスクトップアプリ

管理パネルは**Tauri**デスクトップアプリ（旧Electronアプリの代替）で実行されます。TauriアプリはバックグラウンドタスクでHTTPサーバーを起動し、WebViewウィンドウを開きます。AIクライアントはstdioトランスポート用に`android-mcp-server`バイナリを直接起動します。

## ビルド

```
npm run build         # vite build（UI）+ biome:check（lint）+ trivy:scan（ブロッキングゲート）
npm run build:ui      # 管理UIバンドルのみビルド
npm run build:rust    # cargo build --release -p mcp-server（Rustバックエンド）
npm run build:tauri   # cargo build --release -p android-ui-mcp-server-app（Tauriアプリ）
npm run dev           # 開発モードでサーバーを実行（cargo run -p mcp-server）
npm start             # devと同じ（cargo run -p mcp-server）
```

## テスト

```
cargo test -p mcp-server    # Rustユニットテスト
cargo test -p mcp-common    # 共有クレートのテスト
cargo clippy -p mcp-server  # lint（pedantic/nurseryゲート）
```

詳細は[AGENTS.md](AGENTS.md)を参照してください。

## セキュリティ（Trivy CVEスキャン）

このプロジェクトは [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) を使用して、Aqua Security の [Trivy](https://aquasecurity.github.io/trivy/) 脆弱性スキャナーを実行します。`trivy-scan` は初回使用時に、お使いの OS/CPU 用の公式 Trivy バイナリーをダウンロードし、SHA-256 チェックサムを検証して、ユーザーキャッシュディレクトリにキャッシュします。手動でのインストールは必要ありません。

```
npm run trivy:scan  # HIGH/CRITICALスキャン（テーブル出力）; trivy.yaml で設定
```

CI（`.github/workflows/ci.yml`）では、`test` ジョブが `trivy:scan` をブロッキングゲートとして含む完全な Wireit ビルドに加え、`cargo check` と `cargo clippy` を実行します。別の `security-reports` ジョブが JSON + HTML レポートをアーティファクトとして生成します。

## ライブラリとツール

このプロジェクトは、モダンなツールチェーンで構築されています。主なライブラリとツール：

| ツール | バージョン | 役割 |
|--------|-----------|------|
| [Rust](https://www.rust-lang.org/) | stable | バックエンドサーバー（82のMCPツール、HTTP、stdio、scrcpy、OCR） |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | フロントエンドUIのみ（React 19 + Ant Design 6） |
| [Vite](https://vitejs.dev/) | 8.x | 管理UIバンドラー |
| [Biome](https://biomejs.dev/) | 2.x | Lint + フォーマット（ESLint/Prettier代替、`all`ルール + nursery） |
| [Wireit](https://github.com/google/wireit) | 0.14.x | キャッシュ付きビルドオーケストレーター（`npm run build`ステップを連結） |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVEスキャン（`@b2bc-devkit/trivy-scan`ラッパー） |
| [Tauri](https://tauri.app/) | 2.x | 管理ダッシュボードのデスクトップシェル（Electronの代替） |

ビルドステップ（`vite`、`biome:check`、`trivy:scan`）はWireit経由で接続され、キャッシュ付きの単一の`npm run build`として実行されます。Rustは`cargo check`と`cargo clippy`で検証されます。

## 起動時WiFiセットアップ

- デフォルトでは、インタラクティブなWiFi起動ウィザードがMCP起動時に**常に実行**され、ブラウザでWeb UIを開きます。
- `ADB_WIFI_STARTUP_PROMPT=0`（または`false` / `no` / `off`）で明示的に無効化できます。
- ウィザードが無効化されている場合（`ADB_WIFI_STARTUP_PROMPT=0`）、サーバーはUIを開かずに環境変数（`ADB_WIFI_PAIRING_*`、`ADB_WIFI_CONNECT_*`）を使用できます。

詳細は[WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md)を参照してください。

## デバイス選択（`serial`）

デバイス上でコマンドを実行するツールは、オプションの`serial`フィールドをサポートしています。

### 動作

- `serial`を指定した場合 → コマンドは指定されたデバイスを対象とします、
- `serial`を省略し、`device`がちょうど1つの場合 → サーバーが自動的に選択します、
- `serial`を省略し、`device`が複数ある場合 → サーバーはシリアルのリストと例を含む明確なエラーを返します。

エラーの例：

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

`run-as`を介してアプリケーションのUIDコンテキストでコマンドを実行します。

### パラメータ

- `packageName`（必須） — 例：`com.mparted`
- `command`（必須） — `run-as`配下で実行されるシェルコマンド
- `serial`（オプション） — 対象デバイス

### 使用例

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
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
- キュースロットの待機時間は`MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS`で変更できます（デフォルト`20000`）。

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

各ツールの詳細ドキュメント（パラメータ、例）は`docs/tools/`ディレクトリにあります：

- `docs/tools/ar/` — アラビア語のドキュメント
- `docs/tools/de/` — ドイツ語のドキュメント

## CI

`.github/workflows/ci.yml`は`main`へのpush/PRで実行され、`ubuntu-latest`と`windows-latest`の両方で実行されます：
- `npm ci && npm run build && npm run test:coverage`
- 個別の`security-scan`ジョブがTrivy CVEスキャン（HIGH/CRITICAL、`--ignore-unfixed`）を実行します
