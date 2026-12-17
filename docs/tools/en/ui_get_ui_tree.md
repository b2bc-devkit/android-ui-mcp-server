# ui_get_ui_tree

Dump the full UI accessibility tree of the current screen.

## Description

Returns the raw UIAutomator2 XML hierarchy of all visible UI elements. Useful for understanding the full screen structure, inspecting element attributes, and building XPath selectors.

The output can be large for complex screens. Use `ui_find_elements` or `ui_get_clickable_elements` for targeted queries.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| serial | string | | Optional device serial when multiple devices are connected |

## Examples

```json
{}
```
