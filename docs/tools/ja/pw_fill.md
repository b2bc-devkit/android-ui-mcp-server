# pw_fill

Playwrightスタイルのセレクタを使用して入力要素に値を入力します。

## 説明

注入されたPlaywright自動化エンジン経由で接続されたWebView内のinput/textarea要素を特定し、クリアしてから指定された値を入力します。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | ✓ | 入力要素をターゲットとするPlaywrightスタイルのセレクタ |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
| value | string | ✓ | 入力に入力する値 |
<!-- TOOL_PARAMETERS_END -->

## 注意

- 入力前に既存の値をクリアします
- フォームを送信するには入力後に `pw_press` で `Enter` を押してください

## 例

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
