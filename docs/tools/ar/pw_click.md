# pw_click

النقر على عنصر في WebView باستخدام محدد بنمط Playwright.

## الوصف

يحدد موقع العنصر عبر محرك أتمتة Playwright المُحقن، ثم ينقر عليه. يدعم جميع أنواع محددات Playwright بما في ذلك CSS وXPath ومحددات النص والدور.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | محدد بنمط Playwright (CSS، XPath، `text=`، `role=`، إلخ.) |
| timeout | number | | افتراضي المتصفح | مهلة عملية Playwright بالميلي ثانية |
| timeoutMs | number | | 30000 | مهة CDP RPC بالميلي ثانية. زيّدها عندما يكون WebView أو الصفحة بطيئة في الاستجابة |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- استخدم `timeout` للتحكم في مدة انتظار Playwright حتى يصبح العنصر قابلاً للنقر
- استخدم `timeoutMs` للتحكم في مدة الانتظار حتى يستجيب السكربت المُحقن

## أمثلة

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": "text=Login", "timeout": 5000 }
```
