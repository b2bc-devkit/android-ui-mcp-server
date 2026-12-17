# pw_health_check

فحص صحة استجابة WebView والصفحة.

## الوصف

ينفّذ تعبير JavaScript بسيط في WebView المتصل للتحقق من تحميل الصفحة ووجود React وجاهزية DOM. يُرجع حالة الصفحة وعنوانها وعنوان URL ووقت الاستجابة بالميلي ثانية. مفيدة للتشخيص السريع للتأكد من أن WebView متصل ومستجيب قبل تشغيل أدوات أتمتة أخرى.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- يُرجع `pageLoaded` و`hasReact` و`domReady` و`lastResponseMs` و`title` و`url`
- استخدمها للتحقق من استجابة WebView قبل تنفيذ عمليات أتمتة معقدة

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
