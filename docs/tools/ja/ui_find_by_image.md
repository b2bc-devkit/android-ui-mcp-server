# ui_find_by_image

画面上のテンプレート画像の一致によりUI要素を検索します。

## 説明

テンプレート画像（ファイルパスまたはbase64エンコードのいずれか）を取得し、テンプレートマッチングを使用して現在のデバイス画面上で検索します。テンプレートが見つかった画面座標を返します。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| templatePath | string | (またはbase64) | — | テンプレート画像ファイルのパス |
| templateBase64 | string | (またはpath) | — | base64エンコードされたテンプレート画像 |
| threshold | number | | 0.8 | 一致しきい値（0–1）。高い = より厳密なマッチング |
| returnAll | boolean | | false | しきい値以上のすべての一致を返す。デフォルトは最良の一致のみ返す。 |
| serial | string | | — | オプションのデバイスシリアル |

## 注意

- テンプレート画像はデバイスと同じ解像度で画面のクロップ部分である必要があります。
- `threshold` を低くするとより緩やかなマッチングが可能ですが、誤検出が返される可能性があります。

## 例

```json
{
  "templatePath": "/path/to/button_template.png",
  "threshold": 0.9
}
```

```json
{
  "templateBase64": "<base64 string>",
  "returnAll": true,
  "threshold": 0.75
}
```
