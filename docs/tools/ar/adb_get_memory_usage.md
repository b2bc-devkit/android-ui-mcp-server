# adb_get_memory_usage

الحصول على إحصائيات استخدام الذاكرة لتطبيق Android.

## الوصف

يُرجع تفصيل PSS (Proportional Set Size) بما في ذلك الكومة الأصلية وكومة Dalvik والرسومات والمكدس والذاكرة الإجمالية. جميع القيم بالكيلوبايت.

يستخدم `adb shell dumpsys meminfo <packageName>` في الخلفية.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| package | string | ✓ | اسم حزمة التطبيق، مثل `com.example.myapp` |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
