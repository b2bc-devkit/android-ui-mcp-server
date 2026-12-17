# ui_grant_permission

منح صلاحية وقت تشغيل لتطبيق عبر حوار نظام أو ADB.

## الوصف

يحاول منح صلاحية وقت تشغيل لتطبيق. أولاً يحاول إيجاد ونقر الزر المناسب في حوار صلاحيات مرئي. إذا لم يكن هناك حوار موجود، يعود إلى `adb shell pm grant`.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| package | string | ✓ | اسم حزمة التطبيق، مثل `com.example.myapp` |
| permission | string | ✓ | اسم الصلاحية الكامل، مثل `android.permission.CAMERA` |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```
<!-- TOOL_EXAMPLES_END -->
