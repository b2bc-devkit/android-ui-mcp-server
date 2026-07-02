# adb_pull

سحب ملف من جهاز Android المتصل إلى الجهاز المحلي.

## الوصف

ينقل ملفًا من نظام ملفات الجهاز إلى مسار محلي باستخدام `adb pull`.

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| remotePath | string | ✓ | المسار على الجهاز، مثل `/sdcard/DCIM/photo.jpg` |
| localPath | string | ✓ | المسار المحلي حيث يجب حفظ الملف |
| serial | string | | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة |

## أمثلة

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
