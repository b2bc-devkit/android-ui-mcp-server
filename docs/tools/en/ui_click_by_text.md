# ui_click_by_text

Click a native UI element by matching its visible text.

## Description

Searches the current UI hierarchy for an element whose text or content description matches the given string, then clicks it. Supports exact and partial text matching.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| text | string | ✓ | Text content of the element to click |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
