# ui_dismiss_dialog

ダイアログまたはパーミッションポップアップ内のボタンを自動的に検索してクリックします。

## 説明

UI階層をスキャンして一般的なダイアログ/ポップアップボタンラベルを探し、適切なものをクリックします。このツールは、ボタンテキストを知る必要なく、システムパーミッションダイアログ、確認ダイアログ、カスタムアラートダイアログを処理します。

### 組み込みラベルセット

- **Accept**（デフォルト）: Allow、OK、Grant、Accept、Yes、Confirm、Continue、Proceed、Agree、Sure、Done
- **Reject**: Deny、Cancel、No、Decline、Disagree、Close、Dismiss、Skip、Not Now、Never

カスタムラベルは組み込みセットより先にチェックされます。

## パラメータ

| パラメータ | 型 | 必須 | デフォルト | 説明 |
|-----------|------|----------|---------|-------------|
| action | string | | `accept` | `accept` はAllow/OK/Grantなどをクリック。`reject` はDeny/Cancelなどをクリック。 |
| customLabels | string[] | | — | 検索するカスタムボタンラベル（組み込みラベルより先にチェック） |
| serial | string | | — | オプションのデバイスシリアル |

## 例

パーミッションダイアログを許可:
```json
{}
```

ダイアログを閉じる/キャンセル:
```json
{ "action": "reject" }
```

カスタムボタンラベル:
```json
{ "customLabels": ["Got it", "Understood"] }
```
