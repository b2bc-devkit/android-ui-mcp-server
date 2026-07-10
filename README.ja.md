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

各ツールは`McpTool`インターフェースを実装するクラスとして実装されています（`src/tools/McpTool.ts`を参照）。Java風の規約に従っています：**1クラス = 1ファイル**、ファイル名 = クラス名（PascalCase）、例：`DevicesTool.ts` → `adb_devices`。

```
src/tools/
├── McpTool.ts            # 共通インターフェース
├── registry.ts           # 全ツールの中央登録
├── invocationContext.ts  # ロギング用のAsyncLocalStorageコンテキスト
├── toolProgress.ts       # 進捗報告
├── adb/                  # 22のADBツール
├── ui/                   # 32のUIツール
└── pw/                   # 28のPlaywright/WebViewツール
```

### 管理UIとi18n

Webインターフェース（管理パネル）は`ui/src/`にあります。モジュラーなReact 19アーキテクチャで再構築されており、すべてのコンポーネント、フック、ユーティリティがJSDoc付きの個別ファイルになっています。

```
ui/src/
├── App.tsx               # ルートコンポーネント — フックとコンポーネントを接続（約600行）
├── types.ts              # 共有型（Snapshot、ActiveSession、SetupPhase、…）
├── i18n/                 # 国際化（12言語）
│   ├── index.ts          #   バンドルアグリゲータ、t()、detectLocale()
│   ├── types.ts          #   Locale、LocaleOption型
│   └── ui/               #   UI文字列（約160キー × 12言語、en = 真の情報源）
├── hooks/                # Reactフック（各状態/ロジックは個別ファイル）
│   ├── useSocket.ts      #   Socket.io接続 + diagnostic-snapshot/logイベント
│   ├── useBootstrap.ts   #   初回/bootstrapフェッチ（TanStack Query）
│   ├── useWizard.ts      #   ウィザード状態 + APIハンドラ（transport、pairing、connect）
│   ├── useSessions.ts    #   セッション管理（disconnect、reconnect、quick-reconnect）
│   ├── useConsole.ts     #   コンソール自動スクロール + SimpleBar ref
│   ├── useConnectLookup.ts # Connect-lookup情報アラートのフェードアニメーション
│   └── useTools.ts       #   ツール展開 + MDドキュメントフェッチ
├── components/           # UIコンポーネント（1ファイル = 1コンポーネント）
│   ├── Header.tsx        #   ヘッダー（ロゴ、ADB、言語、テーマ、ピン）
│   ├── InfoSection.tsx   #   ステータス/情報バナー
│   ├── SessionsList.tsx  #   アクティブセッション + クイック再接続
│   ├── Wizard.tsx        #   4ステップペアリングウィザード（USB/WiFi/QR/Manual/Connect）
│   ├── AgentsList.tsx    #   バッジ付きAIエージェント
│   ├── ToolProgress.tsx  #   プログレスバー付き呼び出し履歴
│   ├── ToolsList.tsx     #   MDドキュメントと履歴付きツールリスト
│   └── Diagnostics.tsx   #   診断パネル（コンソール、フェーズ、ソケット、ログ）
└── utils/                # 純粋なヘルパー関数（React依存なし）
    ├── sessionHelpers.ts #   dedupeSessions、normalizeSnapshot、getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs、translateUiLogMessage、isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate、formatJson、escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay、getSocketDisplay、logBadgeColor、…
```

英語バンドル（`i18n/ui/en.ts`）がUIキーの真の情報源であり、他の言語は実行時に`en`から欠落キーを継承します。キーは型安全（`UiStrings = typeof en`）であり、キーのタイプミスはコンパイル時に`tsc`で検出されます。

### Electron

管理パネルはシステムのデフォルトブラウザではなく、専用の**Electron**アプリ（v43）で実行されます。MCPサーバーがメインプロセスであり、起動後にHTTPポートを選択すると、Electronプロセスをデタッチされた子プロセス（`stdio: 'ignore'`）として起動します。Electronはテンポラリファイルからポートを読み取り、`http://127.0.0.1:{port}/`を読み込みます。これにより、サーバーのstdioはAIエージェント（MCPプロトコル）に接続されたまま、ElectronはUIウィンドウとして独立して実行されます。

Electronが利用できない場合（CI、ヘッドレス環境など）、サーバーはフォールバックとしてデフォルトブラウザを自動的に開きます。

```
electron/
└── launcher.cjs        # Electronメインプロセス — 唯一のエントリポイント、サーバー起動 + ダッシュボードを開く
```

## ビルド

```
npm run build         # vite build（UI）+ tsc（サーバー）+ knip + trivy:scan（ブロッキングゲート）
npm run build:ui      # 管理UIバンドルのみビルド
npm run build:full    # ビルド（build と同じ、後方互換性のために維持）
npm run knip          # 単体のデッドコードスキャン（knip）
npm run dev           # 開発モードでサーバーを実行（tsx、Electron自動起動）
npm start             # コンパイル済みサーバーを実行（node dist/index.js、Electron自動起動）
npm run electron      # Electron単体実行（既に実行中のサーバーに接続）
```

## テスト

```
npm test             # フルスイート（vitest run）; MCP_TEST_SERIALがない場合e2eはスキップ
npm run test:watch   # ウォッチモード
npm run test:coverage
npm run test:emulator  # AVDエミュレータを起動してフルテストを実行（e2e + テストエージェント）
npm run test:device    # 実機を選択してフルテストを実行
```

詳細は[AGENTS.md](AGENTS.md)を参照してください。

## セキュリティ（Trivy CVEスキャン）

このプロジェクトは [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) を使用して、Aqua Security の [Trivy](https://aquasecurity.github.io/trivy/) 脆弱性スキャナーを実行します。`trivy-scan` は初回使用時に、お使いの OS/CPU 用の公式 Trivy バイナリーをダウンロードし、SHA-256 チェックサムを検証して、ユーザーキャッシュディレクトリにキャッシュします。手動でのインストールは必要ありません。

単一のタスク `npm run trivy:scan` が `trivy.yaml` で設定されています。

```
npm run trivy:scan  # HIGH/CRITICALスキャン（テーブル出力）; trivy.yaml で設定
```

CI（`.github/workflows/ci.yml`）では、`test` ジョブが `trivy:scan` をブロッキングゲートとして含む完全な Wireit ビルドを実行し、別の `security-reports` ジョブが JSON + HTML レポートをアーティファクトとして生成します。

## デッドコード解析（Knip）

このプロジェクトは[Knip](https://knip.dev/)を使用して、未使用のファイル、エクスポート、依存関係、型を検出します。
Knipは`npm run build`の**ブロッキングステップ**（`tsc`の後）であるため、デッドコードが見つかるとローカルでもCIでもビルドが失敗します。

```
npm run knip              # 単体スキャン（問題が見つかった場合は終了コード1）
npx knip --no-exit-code   # 終了コードなしでレポート
```

設定は`knip.json`にあります。エントリポイント：`scripts/*.mjs`、`ui/src/App.tsx`、`tests/**/*.test.ts`
（knipは`package.json`/`tsconfig.json`から`src/index.ts`と`ui/src/main.tsx`を自動検出します）。

## ライブラリとツール

このプロジェクトは、CPUを考慮したモダンなツールチェーンで構築されています。主なライブラリとツール：

| ツール | バージョン | 役割 |
|--------|-----------|------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | 型安全なサーバー + UI（strictモード） |
| [Vite](https://vitejs.dev/) | 8.x | 管理UIバンドラー（React 19 + Ant Design 6） |
| [Vitest](https://vitest.dev/) | 4.x | テストランナー（ユニット + コントラクト + e2e） |
| [Biome](https://biomejs.dev/) | 2.x | Lint + フォーマット（ESLint/Prettier代替、`all`ルール + nursery） |
| [Knip](https://knip.dev/) | 6.x | デッドコード解析（ブロッキングビルドステップ） |
| [Wireit](https://github.com/google/wireit) | 0.14.x | キャッシュ付きビルドオーケストレーター（`npm run build`ステップを連結） |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVEスキャン（`@b2bc-devkit/trivy-scan`ラッパー） |
| [Electron](https://www.electronjs.org/) | 43.x | 管理ダッシュボードのデスクトップシェル |

すべてのビルドステップ（`tsc`、`vite`、`knip`、`biome:check`、`trivy:scan`）は
Wireit経由で接続され、キャッシュと並列実行により単一の`npm run build`として実行されます。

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
