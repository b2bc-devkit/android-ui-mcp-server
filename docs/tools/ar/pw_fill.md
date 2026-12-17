# pw_fill

تعبئة عنصر إدخال بقيمة باستخدام محدد بنمط Playwright.

## الوصف

يحدد موقع عنصر إدخال/منطقة نص في WebView المتصل عبر محرك أتمتة Playwright المُحقن، يمسحه، ويكتب القيمة المحددة.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | ✓ | محدد بنمط Playwright يستهدف عنصر الإدخال |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
| value | string | ✓ | القيمة المراد تعبئتها في الإدخال |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- يمسح القيمة الموجودة قبل التعبئة
- استخدم `pw_press` مع `Enter` بعد التعبئة لإرسال النماذج

## أمثلة

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
