# adb_app_logs

الحصول على سجلات شاملة ومصنّفة من تطبيق Android.

## الوصف

يسترجع السجلات من مصادر متعددة وينظّمها في فئات: سجلات تطبيقات Java/Kotlin، سجلات وحدة تحكم JavaScript الخاصة بـ WebView/React Native/Capacitor، سجلات NDK الأصلية C/C++، سجلات النظام (ActivityManager، PackageManager)، وسجلات الأعطال (FATAL EXCEPTIONS، ANR، الأعطال الأصلية).

يدعم الاستعلام التزايدي (`incrementalMode`) بحيث تحصل فقط على السجلات منذ آخر استدعاء — مفيد للمراقبة المستمرة دون إدخالات مكررة.

يستخدم تصفية السجلات `adb logcat` مع تصفية قائمة على PID مشتقة من اسم الحزمة، مما يضمن إرجاع السجلات من التطبيق المستهدف فقط.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | اسم حزمة التطبيق، مثل `com.example.myapp` |
| lines | number | | 200 | الحد الأقصى لأسطر السجل لكل فئة |
| logLevel | string | | `DEBUG` | الحد الأدنى للمستوى: `VERBOSE`، `DEBUG`، `INFO`، `WARN`، `ERROR`، `FATAL` |
| includeAppLogs | boolean | | true | تضمين سجلات تطبيقات Java/Kotlin |
| includeWebViewLogs | boolean | | true | تضمين سجلات وحدة تحكم JS الخاصة بـ WebView/React Native |
| includeNativeLogs | boolean | | true | تضمين سجلات NDK الأصلية C/C++ |
| includeSystemLogs | boolean | | true | تضمين سجلات النظام المتعلقة بالتطبيق |
| includeCrashLogs | boolean | | true | تضمين سجلات الأعطال وتتبعات المكدس |
| since | string | | — | إرجاع السجلات منذ هذا الطابع الزمني فقط (مثل `"MM-DD HH:MM:SS.mmm"`، أو نسبي مثل `"1h"`، `"30m"`، `"5s"`) |
| incrementalMode | boolean | | false | إرجاع السجلات منذ آخر استدعاء لهذه الأداة لهذه الحزمة فقط |
| clearBuffer | boolean | | false | مسح مخزن logcat المؤقت قبل القراءة |
| serial | string | | — | الرقم التسلسلي للجهاز المستهدف عند اتصال أجهزة متعددة |

## ملاحظات

- قد تحتوي سجلات WebView على إدخالات مكررة إذا كان كل من `includeWebViewLogs` و `includeAppLogs` مُفعّلًا.
- يتتبع `incrementalMode` طابع زمني آخر استعلام لكل حزمة في الذاكرة طوال عمر جلسة خادم MCP.
- استخدم `since` للاستعلامات التاريخية لمرة واحدة؛ استخدم `incrementalMode` لحلقات الاستعلام المتكررة.

## أمثلة

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
