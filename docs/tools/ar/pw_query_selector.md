# pw_query_selector

إيجاد أول عنصر DOM مطابق لمحدد بنمط Playwright في WebView.

## الوصف

يستخدم محرك أتمتة Playwright المُحقن لتحديد موقع أول عنصر يطابق المحدد. يُرجع خصائص العنصر وسماته ومربع الإحاطة الخاص به.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | محدد بنمط Playwright (CSS، XPath، `text=`، `role=`، إلخ.) |
| timeoutMs | number | | 30000 | مهلة CDP RPC بالميلي ثانية |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## أمثلة

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
