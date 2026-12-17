# pw_wait_for_selector

الانتظار حتى يظهر عنصر مطابق لمحدد بنمط Playwright في WebView.

## الوصف

يستخدم محرك أتمتة Playwright المُحقن للاستعلام حتى يكون العنصر المحدد في الحالة المطلوبة (`attached` أو `visible`). يُلقي استثناء إذا تم بلوغ المهلة.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | محدد بنمط Playwright |
| serial | string |  | — | الرقم التسلسلي الاختياري للجهاز |
| timeoutMs | number |  | `5000` | مهلة CDP RPC بالميلي ثانية. زيّدها عندما يكون WebView أو الصفحة بطيئة في الاستجابة |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- `attached` — العنصر موجود في DOM (قد يكون مخفيًا)
- `visible` — العنصر مرئي في إطار العرض

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
