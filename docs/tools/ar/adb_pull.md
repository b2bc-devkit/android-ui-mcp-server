# adb_pull

سحب ملف من جهاز Android المتصل إلى الجهاز المحلي.

## الوصف

ينقل ملفًا من نظام ملفات الجهاز إلى مسار محلي باستخدام `adb pull`.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| localPath | string | ✓ | المسار المحلي حيث يجب حفظ الملف |
| remotePath | string | ✓ | المسار على الجهاز، مثل `/sdcard/DCIM/photo.jpg` |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
