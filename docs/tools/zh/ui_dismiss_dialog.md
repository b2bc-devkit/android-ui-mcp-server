# ui_dismiss_dialog

自动查找并点击对话框或权限弹窗中的按钮。

## 描述

扫描 UI 层级以查找常见的对话框/弹窗按钮标签，并点击适当的按钮。此工具处理系统权限对话框、确认对话框和自定义警告对话框，无需知道确切的按钮文本。

### 内置标签集

- **接受**（默认）：Allow、OK、Grant、Accept、Yes、Confirm、Continue、Proceed、Agree、Sure、Done
- **拒绝**：Deny、Cancel、No、Decline、Disagree、Close、Dismiss、Skip、Not Now、Never

自定义标签在内置集之前检查。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| buttonText | string |  | 要点击的对话框按钮的文本（默认 "OK"） |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
