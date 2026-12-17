# ui_dismiss_dialog

ダイアログまたはパーミッションポップアップ内のボタンを自動的に検索してクリックします。

## 説明

UI階層をスキャンして一般的なダイアログ/ポップアップボタンラベルを探し、適切なものをクリックします。このツールは、ボタンテキストを知る必要なく、システムパーミッションダイアログ、確認ダイアログ、カスタムアラートダイアログを処理します。

### 組み込みラベルセット

- **Accept**（デフォルト）: Allow、OK、Grant、Accept、Yes、Confirm、Continue、Proceed、Agree、Sure、Done
- **Reject**: Deny、Cancel、No、Decline、Disagree、Close、Dismiss、Skip、Not Now、Never

カスタムラベルは組み込みセットより先にチェックされます。

## パラメータ

<!-- TOOL_PARAMETERS_START -->
| パラメータ | 型 | 必須 | 説明 |
|-----------|------|----------|-------------|
| buttonText | string |  | クリックするダイアログボタンのテキスト（デフォルト "OK"） |
| serial | string |  | オプションのデバイスシリアル |
<!-- TOOL_PARAMETERS_END -->

## 例

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
