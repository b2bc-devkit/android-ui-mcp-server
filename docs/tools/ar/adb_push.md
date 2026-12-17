# adb_push

دفع ملف من الجهاز المحلي إلى جهاز Android المتصل.

## الوصف

ينقل ملفًا محليًا إلى نظام ملفات الجهاز باستخدام `adb push`.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| localPath | string | ✓ | المسار المحلي للملف المراد دفعه |
| remotePath | string | ✓ | المسار البعيد على الجهاز حيث يجب حفظ الملف |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
