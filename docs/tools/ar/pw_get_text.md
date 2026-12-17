# pw_get_text

الحصول على المحتوى النصي لعنصر في WebView.

## الوصف

يحدد موقع العنصر عبر محرك أتمتة Playwright المُحقن ويُرجع محتواه النصي الكامل (`element.textContent`)، مع إزالة المسافات البيضاء البادئة واللاحقة.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | ✓ | محدد بنمط Playwright |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

```json
{ "selector": "h1" }
```

```json
{ "selector": ".error-message" }
```
