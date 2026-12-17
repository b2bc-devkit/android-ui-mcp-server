# ui_dismiss_dialog

Automatically find and click a button in a dialog or permission popup.

## Description

Scans the UI hierarchy for common dialog/popup button labels and clicks the appropriate one. This tool handles system permission dialogs, confirmation dialogs, and custom alert dialogs without needing to know the exact button text.

### Built-in Label Sets

- **Accept** (default): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Reject**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Custom labels are checked before the built-in sets.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| buttonText | string |  | Text of the dialog button to click (default "OK") |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
