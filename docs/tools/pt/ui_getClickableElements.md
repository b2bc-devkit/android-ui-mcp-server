<!-- TODO: translate to Português -->
# ui_getClickableElements

Get all interactive (clickable/focusable) elements from the current UI hierarchy.

## Description

Dumps the current UI hierarchy and returns only elements that are clickable or focusable, with their text labels, resource IDs, content descriptions, and center tap coordinates.

Use this when you need to quickly find all interactive elements without parsing the full UI tree.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| includeFocusable | boolean | | true | Also include focusable elements that are not explicitly clickable |
| packageName | string | | — | Filter by package name — only return elements from this package |
| serial | string | | — | Device serial (optional, uses first device if omitted) |

## Examples

```json
{}
```

```json
{ "packageName": "com.example.app", "includeFocusable": false }
```
