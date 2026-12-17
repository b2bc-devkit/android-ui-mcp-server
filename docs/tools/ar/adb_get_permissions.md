# adb_get_permissions

سرد جميع الصلاحيات المُعلنة والمطلوبة من حزمة، بما في ذلك حالة المنح.

## الوصف

يُرجع جميع الصلاحيات المُعلنة في `AndroidManifest.xml` الخاص بالتطبيق، وما إذا كانت كل صلاحية ممنوحة أو مرفوضة، ونوع الصلاحية (`dangerous`، `normal`، `signature`، أو `unknown`).

مفيد لتصحيح المشكلات المتعلقة بالصلاحيات دون قراءة ضجيج logcat.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| package | string | ✓ | اسم الحزمة، مثل `com.example.app` |
| serial | string |  | الرقم التسلسلي للجهاز (اختياري، يستخدم الجهاز الأول إذا تم حذفه) |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
