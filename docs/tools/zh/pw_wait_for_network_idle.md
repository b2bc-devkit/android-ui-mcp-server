# pw_wait_for_network_idle

等待 WebView 没有挂起的 XHR 或 fetch 请求。

## 描述

监控已连接 WebView 的活动网络请求，在指定空闲时间内没有挂起的 XHR 或 fetch 请求时完成。适用于在页面导航或触发网络活动的操作之后等待。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | 可选设备序列号 |
| timeoutMs | number |  | `5000` | 最大等待时间（毫秒） |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 仅监控 XHR 和 fetch——不跟踪 WebSocket 或其他协议
- 在导航或触发 API 调用的按钮按下之后使用
- 对于慢速网络条件增加 `timeout`

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
