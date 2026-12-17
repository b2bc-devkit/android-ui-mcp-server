# ui_get_clickable_elements

从当前 UI 层级获取所有可交互（可点击/可聚焦）元素。

## 描述

转储当前 UI 层级并仅返回可点击或可聚焦的元素，包含其文本标签、资源 ID、内容描述和中心轻触坐标。

当需要快速查找所有可交互元素而无需解析完整 UI 树时使用此工具。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| includeFocusable | boolean | | true | 同时包含未明确标记为可点击但可聚焦的元素 |
| packageName | string | | — | 按包名过滤——仅返回此包的元素 |
| serial | string | | — | 设备序列号（可选，省略时使用第一个设备） |

## 示例

```json
{}
```

```json
{ "packageName": "com.example.app", "includeFocusable": false }
```
