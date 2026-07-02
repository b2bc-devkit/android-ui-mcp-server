# pw_fill

تعبئة عنصر إدخال بقيمة باستخدام محدد بنمط Playwright.

## الوصف

يحدد موقع عنصر إدخال/منطقة نص في WebView المتصل عبر محرك أتمتة Playwright المُحقن، يمسحه، ويكتب القيمة المحددة.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | محدد بنمط Playwright يستهدف عنصر الإدخال |
| value | string | ✓ | — | القيمة المراد تعبئتها في الإدخال |
| timeout | number | | افتراضي المتصفح | مهلة عملية Playwright بالميلي ثانية |
| timeoutMs | number | | 30000 | مهلة CDP RPC بالميلي ثانية. زيّدها عندما يكون WebView أو الصفحة بطيئة في الاستجابة |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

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
