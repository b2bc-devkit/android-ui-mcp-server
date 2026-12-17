# pw_get_text

WebView内の要素のテキストコンテンツを取得します。

## 説明

注入されたPlaywright自動化エンジン経由で要素を特定し、その完全なテキストコンテンツ（`element.textContent`）を前後の空白をトリミングして返します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwrightスタイルのセレクタ |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
