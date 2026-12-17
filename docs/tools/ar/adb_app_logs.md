# adb_app_logs

الحصول على سجلات شاملة ومصنّفة من تطبيق Android.

## الوصف

يسترجع السجلات من مصادر متعددة وينظّمها في فئات: سجلات تطبيقات Java/Kotlin، سجلات وحدة تحكم JavaScript الخاصة بـ WebView/React Native/Capacitor، سجلات NDK الأصلية C/C++، سجلات النظام (ActivityManager، PackageManager)، وسجلات الأعطال (FATAL EXCEPTIONS، ANR، الأعطال الأصلية).

يدعم الاستعلام التزايدي (`incrementalMode`) بحيث تحصل فقط على السجلات منذ آخر استدعاء — مفيد للمراقبة المستمرة دون إدخالات مكررة.

يستخدم تصفية السجلات `adb logcat` مع تصفية قائمة على PID مشتقة من اسم الحزمة، مما يضمن إرجاع السجلات من التطبيق المستهدف فقط.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| count | number |  | الحد الأقصى لأسطر السجل لكل فئة |
| package | string | ✓ | اسم حزمة التطبيق، مثل `com.example.myapp` |
| serial | string |  | الرقم التسلسلي للجهاز المستهدف عند اتصال أجهزة متعددة |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- قد تحتوي سجلات WebView على إدخالات مكررة إذا كان كل من `includeWebViewLogs` و `includeAppLogs` مُفعّلًا.
- يتتبع `incrementalMode` طابع زمني آخر استعلام لكل حزمة في الذاكرة طوال عمر جلسة خادم MCP.
- استخدم `since` للاستعلامات التاريخية لمرة واحدة؛ استخدم `incrementalMode` لحلقات الاستعلام المتكررة.

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
