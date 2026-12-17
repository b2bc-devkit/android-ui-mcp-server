# adb_get_app_info

الحصول على معلومات تفصيلية حول تطبيق Android مثبت.

## الوصف

يُرجع اسم الإصدار ورقم الإصدار ومسار التثبيت ودليل البيانات وAPKs المقسّمة والصلاحيات المُعلنة. يستخدم `adb shell dumpsys package` و `adb shell pm path` في الخلفية.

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
