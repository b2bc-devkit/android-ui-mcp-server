# pw_query_selector_all

إيجاد جميع عناصر DOM المطابقة لمحدد بنمط Playwright في WebView.

## الوصف

يستخدم محرك أتمتة Playwright المُحقن لتحديد موقع جميع العناصر التي تطابق المحدد. يُرجع قائمة بالعناصر مع خصائصها وسماتها ومربعات الإحاطة الخاصة بها.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | محدد بنمط Playwright (CSS، XPath، `text=`، `role=`، إلخ.) |
| timeoutMs | number | | 30000 | مهلة CDP RPC بالميلي ثانية |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## أمثلة

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
