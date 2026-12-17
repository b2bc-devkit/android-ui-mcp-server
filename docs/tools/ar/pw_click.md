# pw_click

النقر على عنصر في WebView باستخدام محدد بنمط Playwright.

## الوصف

يحدد موقع العنصر عبر محرك أتمتة Playwright المُحقن، ثم ينقر عليه. يدعم جميع أنواع محددات Playwright بما في ذلك CSS وXPath ومحددات النص والدور.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | ✓ | محدد بنمط Playwright (CSS، XPath، `text=`، `role=`، إلخ.) |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- استخدم `timeout` للتحكم في مدة انتظار Playwright حتى يصبح العنصر قابلاً للنقر
- استخدم `timeoutMs` للتحكم في مدة الانتظار حتى يستجيب السكربت المُحقن

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
