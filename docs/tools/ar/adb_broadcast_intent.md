# adb_broadcast_intent

إرسال intent بث من Android عبر `adb shell am broadcast`.

## الوصف

يُرسل intent بث إلى تطبيق أو النظام بأكمله. مفيد لتشغيل أحداث النظام، أو اختبار مستقبلات البث، أو استدعاء وظائف مخفية مكشوفة عبر intents.

يدعم إضافات السلاسل النصية والأعداد الصحيحة والقيم المنطقية والأعداد العشرية.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | إجراء intent، مثل `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | الحزمة المستهدفة لتقييد البث |
| component | string | | — | مكوّن صريح، مثل `com.example.app/.MyReceiver` |
| extras | object | | — | إضافات بقيم مفاتيح (سلاسل نصية، أعداد، قيم منطقية) |
| serial | string | | — | الرقم التسلسلي للجهاز المستهدف عند اتصال أجهزة متعددة |

## أمثلة

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
