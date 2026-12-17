# adb_start_activity

بدء نشاط Android عبر `adb shell am start`.

## الوصف

يشغل نشاطًا باستخدام intents صريحة (مكوّن) أو ضمنية (إجراء/بيانات). يدعم إضافات intent (سلسلة نصية، عدد صحيح، قيمة منطقية)، وأعلام intent، والانتظار حتى يتم تشغيل النشاط بالكامل.

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| packageName | string | (أو action) | اسم حزمة التطبيق، مثل `com.example.myapp`. مطلوب ما لم يتم ضبط `action`. |
| activity | string | | اسم فئة النشاط، مثل `.MainActivity` أو `com.example.app.MainActivity`. يُدمج مع `packageName` لتشكيل المكوّن. |
| action | string | | إجراء intent، مثل `android.intent.action.VIEW`. يُستخدم بمفرده أو مع `packageName`/`activity`. |
| data | string | | URI لبيانات intent، مثل `https://example.com` أو `package:com.example.app`. |
| extras | object | | أزواج قيم مفاتيح لتمريرها كإضافات سلسلة نصية. تُمرر الأعداد كـ `--ei`، والقيم المنطقية كـ `--ez`. |
| flags | string | | أعلام intent كـ hex، مثل `0x10000000` (FLAG_ACTIVITY_NEW_TASK). |
| waitForLaunch | boolean | | إذا كان `true`، تضمين علم `-W` بحيث ينتظر الأمر حتى يتم تشغيل النشاط بالكامل. |
| serial | string | | الرقم التسلسلي الاختياري للجهاز عند اتصال أجهزة متعددة. |

## أمثلة

فتح نشاط محدد:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

فتح URL:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

فتح إعدادات التطبيق:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

تمرير إضافات:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
