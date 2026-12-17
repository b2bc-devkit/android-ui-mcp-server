# pw_wait_for_selector

الانتظار حتى يظهر عنصر مطابق لمحدد بنمط Playwright في WebView.

## الوصف

يستخدم محرك أتمتة Playwright المُحقن للاستعلام حتى يكون العنصر المحدد في الحالة المطلوبة (`attached` أو `visible`). يُلقي استثناء إذا تم بلوغ المهلة.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | محدد بنمط Playwright |
| timeout | number | | افتراضي المتصفح | مهلة عملية Playwright بالميلي ثانية |
| timeoutMs | number | | 30000 | مهلة CDP RPC بالميلي ثانية. زيّدها عندما يكون WebView أو الصفحة بطيئة في الاستجابة |
| state | string | | — | `attached` أو `visible`. افتراضي إلى افتراضي Playwright (`visible`) |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## ملاحظات

- `attached` — العنصر موجود في DOM (قد يكون مخفيًا)
- `visible` — العنصر مرئي في إطار العرض

## أمثلة

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
