# ui_rotate

تدوير شاشة الجهاز.

## الوصف

يضبط اتجاه الشاشة إلى الوضع العمودي، أو الأفقي، أو وضع الدوران التلقائي.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| direction | string | ✓ | اتجاه الدوران المستهدف. القيم المسموح بها: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
