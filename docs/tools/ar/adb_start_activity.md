# adb_start_activity

بدء نشاط Android عبر `adb shell am start`.

## الوصف

يشغل نشاطًا باستخدام intents صريحة (مكوّن) أو ضمنية (إجراء/بيانات). يدعم إضافات intent (سلسلة نصية، عدد صحيح، قيمة منطقية)، وأعلام intent، والانتظار حتى يتم تشغيل النشاط بالكامل.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| action | string |  | إجراء intent، مثل `android.intent.action.VIEW`. يُستخدم بمفرده أو مع `packageName`/`activity`. |
| component | string | ✓ | اسم المكوّن، مثل 'com.example/.MainActivity' |
| data | string |  | URI لبيانات intent، مثل `https://example.com` أو `package:com.example.app`. |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة. |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
