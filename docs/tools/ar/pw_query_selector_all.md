# pw_query_selector_all

إيجاد جميع عناصر DOM المطابقة لمحدد بنمط Playwright في WebView.

## الوصف

يستخدم محرك أتمتة Playwright المُحقن لتحديد موقع جميع العناصر التي تطابق المحدد. يُرجع قائمة بالعناصر مع خصائصها وسماتها ومربعات الإحاطة الخاصة بها.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | ✓ | محدد بنمط Playwright (CSS، XPath، `text=`، `role=`، إلخ.) |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
