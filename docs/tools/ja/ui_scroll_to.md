# ui_scroll_to

要素が表示されるように、画面またはスクロール可能なコンテナをスクロールします。

## 説明

指定された方向にスクロールし、ターゲット要素が表示されるまで、またはセレクタで特定された特定の要素までスクロールします。ネイティブUIのスクロール可能コンテナをサポートします。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| selector | string | | スクロール先のターゲット要素のXPathセレクタ |
| direction | string | | スクロール方向: `up`、`down`、`left`、`right` |
| scrollSteps | number | | スクロールステップ数（デフォルト: 5） |
| containerSelector | string | | スクロール可能コンテナのXPath（デフォルトは最初のスクロール可能ビュー） |
| serial | string | | 複数デバイス接続時のオプションデバイスシリアル |

## 例

要素が表示されるまで下にスクロール:
```json
{ "selector": "//node[@text='Footer']", "direction": "down" }
```

水平リストで左にスクロール:
```json
{ "direction": "left", "scrollSteps": 3 }
```
