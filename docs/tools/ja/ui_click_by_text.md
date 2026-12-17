# ui_click_by_text

表示テキストに一致するネイティブUI要素をクリックします。

## 説明

現在のUI階層内でテキストまたはコンテンツ説明が指定された文字列に一致する要素を検索し、クリックします。完全一致と部分一致をサポートします。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| text | string | ✓ | — | 一致させるテキスト |
| exact | boolean | | true | `true` の場合、テキストは完全一致する必要あり。`false` の場合、部分一致を使用。 |
| includeContentDescription | boolean | | true | `contentDescription` / アクセシビリティラベルも検索 |
| clickableOnly | boolean | | true | クリック可能とマークされた要素のみ一致 |
| serial | string | | — | オプションのデバイスシリアル |

## 例

完全一致:
```json
{ "text": "Sign In" }
```

部分一致:
```json
{ "text": "Sign", "exact": false }
```
