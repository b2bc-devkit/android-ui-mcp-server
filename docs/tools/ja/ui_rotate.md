# ui_rotate

デバイス画面を回転します。

## 説明

画面の向きをポートレート、ランドスケープ、または自動回転モードに設定します。

## パラメータ

| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| orientation | string | ✓ | `portrait`、`landscape`、`portrait_reverse`、`landscape_reverse`、または `auto` |
| serial | string | | 複数デバイス接続時のオプションデバイスシリアル |

## 例

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
