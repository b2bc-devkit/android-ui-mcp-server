# adb_set_permission

منح أو إلغاء صلاحية وقت تشغيل Android لتطبيق مثبت.

## الوصف

يستخدم `adb shell pm grant/revoke <package> <permission>` في الخلفية. يجب أن تكون الصلاحية مُعلنة في `AndroidManifest.xml` الخاص بالتطبيق. تعمل هذه الأداة فقط مع الصلاحيات من نوع `dangerous` (صلاحيات وقت التشغيل)؛ لا يمكن تغيير الصلاحيات العادية وصلاحيات التوقيع بهذه الطريقة.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| action | string | ✓ | `grant` للسماح بالصلاحية، `revoke` لإلغائها |
| package | string | ✓ | اسم حزمة التطبيق، مثل `com.example.myapp` |
| permission | string | ✓ | اسم الصلاحية الكامل، مثل `android.permission.CAMERA` |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
