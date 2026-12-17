# ui_webview

Chrome DevTools Protocol（CDP）を使用してWebViewコンテンツを操作します。

## 説明

Android WebView内のWebコンテンツを自動化するためのマルチコマンドインターフェースを提供します。パッケージ名による特定のWebViewへの接続、JavaScriptの実行、DOM要素のクエリ、ナビゲーション、スクリーンショットの撮影、コンソールログの読み取りをサポートします。

このツールは、標準のUIAutomatorではアクセスできないWebコンテンツの自動化を可能にします。ハイブリッドアプリ、アプリ内ブラウザ、React Native、Cordova、その他のWebベースのUIフレームワークが含まれます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| command | string | ✓ | 次のいずれか: `list`、`connect`、`disconnect`、`querySelector`、`click`、`type`、`evaluate`、`getText`、`findByText`、`screenshot`、`getSource`、`navigate`、`getConsoleLog`、`clearConsoleLog` |
| limit | number |  | `getConsoleLog` 用の最近のログ行数 |
| packageName | string |  | `connect` 用のパッケージ名。省略した場合、最初に利用可能なWebViewに自動的に接続します |
| script | string |  | `evaluate` 用のJavaScriptコード |
| selector | string |  | `querySelector` / `click` 用のCSSセレクタ |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| text | string |  | `type` / `findByText` 用のテキスト |
| url | string |  | `navigate` 用のURL |
<!-- TOOL_PARAMETERS_END -->

## コマンド

| コマンド | 説明 |
|---------|-------------|
| `list` | デバッグ用に利用可能なすべてのWebViewを一覧表示します |
| `connect` | 特定のWebViewに接続します（パッケージ名で指定） |
| `disconnect` | 現在のWebViewから切断します |
| `querySelector` | CSSセレクタで要素を検索します |
| `click` | CSSセレクタで要素をクリックします |
| `type` | フォーカスされた要素にテキストを入力します |
| `evaluate` | JavaScriptを実行して結果を返します |
| `getText` | ページからすべてのテキストコンテンツを取得します |
| `findByText` | 特定のテキストを含む要素を検索します |
| `screenshot` | WebViewコンテンツのスクリーンショットを撮影します |
| `getSource` | ページの完全なHTMLソースを取得します |
| `navigate` | URLにナビゲートします |
| `getConsoleLog` | キャプチャされたコンソールログエントリを取得します |
| `clearConsoleLog` | コンソールログバッファをクリアします |

## 例

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
