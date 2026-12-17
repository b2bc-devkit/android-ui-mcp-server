# ui_press_key

Androidデバイスにキーイベントを送信します。

## 説明

`adb shell input keyevent` 経由で `KEYCODE_*` イベントを送信します。名前付きキー（例: `home`、`back`、`enter`、`volume_up`）と直接の数値キーコードをサポートします。

### 一般的なキー名

| キー | 説明 |
|-----|-------------|
| `home` | ホームボタン（KEYCODE_HOME） |
| `back` | 戻るボタン（KEYCODE_BACK） |
| `enter` | Enterキー |
| `space` | スペースバー |
| `delete` / `backspace` | Delete/バックスペース |
| `volume_up` / `volume_down` | 音量キー |
| `power` | 電源ボタン |
| `dpad_up/down/left/right` | D-padナビゲーション |
| `copy` / `paste` / `cut` | クリップボードショートカット |
| `screenshot` | スクリーンショットキー |
| `app_switch` | 最近使ったアプリキー |
| `escape` | Escapeキー |

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| keycode | string | ✓ | キー名（表を参照）または数値のAndroidキーコード |
| serial | string |  | 複数デバイス接続時のオプションデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
