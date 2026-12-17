# adb_shell

تنفيذ أمر shell على جهاز Android المتصل.

## الوصف

يشغل أمر shell عشوائي عبر `adb shell` ويُرجع مخرجاته. يمكن استخدامه للاستعلام عن حالة الجهاز، أو إدارة الحزم، أو فحص نظام الملفات، والمزيد.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| command | string | ✓ | أمر shell المراد تنفيذه |
| runAs | string |  | اسم الحزمة الاختياري لتنفيذ الأمر عبر سياق `run-as <package>` |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة |
| timeoutMs | number |  | تلميح مهلة اختياري بالمللي ثانية |
<!-- TOOL_PARAMETERS_END -->

## أوامر شائعة

| الأمر | الوصف |
|---------|-------------|
| `pm list packages` | سرد جميع الحزم المثبتة |
| `pm list packages -3` | سرد حزم الطرف الثالث فقط |
| `dumpsys battery` | حالة البطارية |
| `getprop ro.build.version.release` | إصدار Android |
| `settings get global airplane_mode_on` | الحصول على إعداد عام |
| `input keyevent 26` | الضغط على زر الطاقة |

## أمثلة

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
