# pw_get_react_fiber_key

اكتشاف تلقائي لبادئة مفتاح React fiber الداخلي المستخدمة في WebView الحالي.

## الوصف

يُلحق React خصائص داخلية مثل `__reactProps$<key>` و`__reactFiber$<key>` بعناصر DOM، حيث `<key>` سلسلة عشوائية تتغير مع كل إعادة بناء/تثبيت للتطبيق. تفحص هذه الأداة أول عنصر فرعي لـ `#root` (أو `document.body`) وتُرجع جميع مفاتيح React الداخلية المكتشفة وبادئة المفتاح المشتركة التي يمكن استخدامها مع `pw_eval`. استدعاء واحد يستبدل نمط الاكتشاف اليدوي.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | ✓ | محدد بنمط Playwright |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- تُرجع `keys` (جميع مفاتيح React الداخلية) و`fiberKeyPrefix` (اللاحقة العشوائية المشتركة)
- مفيدة قبل استخدام `pw_eval` للوصول إلى خصائص React الداخلية

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
