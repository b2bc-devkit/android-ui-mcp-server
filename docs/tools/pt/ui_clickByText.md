<!-- TODO: translate to Português -->
# ui_clickByText

Click a native UI element by matching its visible text.

## Description

Searches the current UI hierarchy for an element whose text or content description matches the given string, then clicks it. Supports exact and partial text matching.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| text | string | ✓ | — | Text to match |
| exact | boolean | | true | If `true`, text must match exactly. If `false`, partial match is used. |
| includeContentDescription | boolean | | true | Also search in `contentDescription` / accessibility label |
| clickableOnly | boolean | | true | Only match elements that are marked as clickable |
| serial | string | | — | Optional device serial |

## Examples

Exact match:
```json
{ "text": "Sign In" }
```

Partial match:
```json
{ "text": "Sign", "exact": false }
```
