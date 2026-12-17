# ui_grant_permission

منح صلاحية وقت تشغيل لتطبيق عبر حوار نظام أو ADB.

## الوصف

يحاول منح صلاحية وقت تشغيل لتطبيق. أولاً يحاول إيجاد ونقر الزر المناسب في حوار صلاحيات مرئي. إذا لم يكن هناك حوار موجود، يعود إلى `adb shell pm grant`.

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| packageName | string | ✓ | اسم حزمة التطبيق، مثل `com.example.myapp` |
| permission | string | ✓ | اسم الصلاحية الكامل، مثل `android.permission.CAMERA` |
| serial | string | | الرقم التسلسلي الاختياري للجهاز |

## أمثلة

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.ACCESS_FINE_LOCATION"
}
```
