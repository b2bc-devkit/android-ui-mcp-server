# adb_get_memory_usage

الحصول على إحصائيات استخدام الذاكرة لتطبيق Android.

## الوصف

يُرجع تفصيل PSS (Proportional Set Size) بما في ذلك الكومة الأصلية وكومة Dalvik والرسومات والمكدس والذاكرة الإجمالية. جميع القيم بالكيلوبايت.

يستخدم `adb shell dumpsys meminfo <packageName>` في الخلفية.

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| packageName | string | ✓ | اسم حزمة التطبيق، مثل `com.example.myapp` |
| serial | string | | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة |

## أمثلة

```json
{ "packageName": "com.example.myapp" }
```
