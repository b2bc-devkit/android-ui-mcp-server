# ui_click_by_text

通过匹配可见文本点击原生 UI 元素。

## 描述

在当前 UI 层级中搜索文本或内容描述匹配给定字符串的元素，然后点击它。支持精确和部分文本匹配。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| text | string | ✓ | — | 要匹配的文本 |
| exact | boolean | | true | 如果为 `true`，文本必须精确匹配。如果为 `false`，使用部分匹配。 |
| includeContentDescription | boolean | | true | 同时在 `contentDescription`/无障碍标签中搜索 |
| clickableOnly | boolean | | true | 仅匹配标记为可点击的元素 |
| serial | string | | — | 可选设备序列号 |

## 示例

精确匹配：
```json
{ "text": "Sign In" }
```

部分匹配：
```json
{ "text": "Sign", "exact": false }
```
