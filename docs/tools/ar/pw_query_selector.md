# pw_query_selector

إيجاد أول عنصر DOM مطابق لمحدد بنمط Playwright في WebView.

## الوصف

يستخدم محرك أتمتة Playwright المُحقن لتحديد موقع أول عنصر يطابق المحدد. يُرجع خصائص العنصر وسماته ومربع الإحاطة الخاص به.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | ✓ | محدد بنمط Playwright (CSS، XPath، `text=`، `role=`، إلخ.) |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
