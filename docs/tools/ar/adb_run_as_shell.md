# adb_run_as_shell

تنفيذ أمر shell على الجهاز باستخدام `run-as` الخاص بـ Android (سياق UID الخاص بالتطبيق).

## الوصف

يشغل أمر shell كما لو كان منفذًا بواسطة التطبيق نفسه، في سياق UID الخاص به. هذا مفيد لقراءة الملفات الخاصة بالتطبيق، أو الوصول إلى التخزين الداخلي للتطبيق، أو تشغيل ثنائيات مُجمّعة مع التطبيق.

> **ملاحظة**: يعمل `run-as` فقط مع التطبيقات القابلة للتصحيح. قد ترفضه إصدارات الإنتاج أو تطبيقات النظام.

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| packageName | string | ✓ | اسم حزمة Android للتشغيل باسمها، مثل `com.example.myapp` |
| command | string | ✓ | أمر shell للتنفيذ تحت سياق run-as |
| serial | string | | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة |

## أمثلة

```json
{
  "packageName": "com.example.myapp",
  "command": "ls /data/user/0/com.example.myapp/files"
}
```

```json
{
  "packageName": "com.example.myapp",
  "command": "cat /data/user/0/com.example.myapp/shared_prefs/settings.xml"
}
```
