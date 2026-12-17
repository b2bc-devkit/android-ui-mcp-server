# ui_get_ui_tree

导出当前屏幕的完整 UI 无障碍树。

## 描述

返回所有可见 UI 元素的原始 UIAutomator2 XML 层次结构。适用于了解完整屏幕结构、检查元素属性以及构建 XPath 选择器。

对于复杂屏幕，输出可能较大。如需针对性查询，请使用 `ui_find_elements` 或 `ui_get_clickable_elements`。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 连接多个设备时的可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

```json
{}
```
