<!-- TODO: translate to Português -->
# ui_dismissDialog

Automatically find and click a button in a dialog or permission popup.

## Description

Scans the UI hierarchy for common dialog/popup button labels and clicks the appropriate one. This tool handles system permission dialogs, confirmation dialogs, and custom alert dialogs without needing to know the exact button text.

### Built-in Label Sets

- **Accept** (default): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Reject**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Custom labels are checked before the built-in sets.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| action | string | | `accept` | `accept` clicks Allow/OK/Grant/etc. `reject` clicks Deny/Cancel/etc. |
| customLabels | string[] | | — | Custom button labels to search for (checked before built-in labels) |
| serial | string | | — | Optional device serial |

## Examples

Accept a permission dialog:
```json
{}
```

Dismiss/cancel a dialog:
```json
{ "action": "reject" }
```

Custom button label:
```json
{ "customLabels": ["Got it", "Understood"] }
```
