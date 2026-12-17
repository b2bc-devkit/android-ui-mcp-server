# adb_set_permission

منح أو إلغاء صلاحية وقت تشغيل Android لتطبيق مثبت.

## الوصف

يستخدم `adb shell pm grant/revoke <package> <permission>` في الخلفية. يجب أن تكون الصلاحية مُعلنة في `AndroidManifest.xml` الخاص بالتطبيق. تعمل هذه الأداة فقط مع الصلاحيات من نوع `dangerous` (صلاحيات وقت التشغيل)؛ لا يمكن تغيير الصلاحيات العادية وصلاحيات التوقيع بهذه الطريقة.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | اسم حزمة التطبيق، مثل `com.example.myapp` |
| permission | string | ✓ | — | اسم الصلاحية الكامل، مثل `android.permission.CAMERA` |
| action | string | | `grant` | `grant` للسماح بالصلاحية، `revoke` لإلغائها |
| serial | string | | — | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة |

## أمثلة

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
