# adb_broadcast_intent

إرسال intent بث من Android عبر `adb shell am broadcast`.

## الوصف

يُرسل intent بث إلى تطبيق أو النظام بأكمله. مفيد لتشغيل أحداث النظام، أو اختبار مستقبلات البث، أو استدعاء وظائف مخفية مكشوفة عبر intents.

يدعم إضافات السلاسل النصية والأعداد الصحيحة والقيم المنطقية والأعداد العشرية.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| action | string | ✓ | إجراء intent، مثل `android.intent.action.BOOT_COMPLETED` |
| extra | string |  | عنصر extra نصي اختياري بالصيغة 'key=value' (يُمرَّر عبر --es) |
| serial | string |  | الرقم التسلسلي للجهاز المستهدف عند اتصال أجهزة متعددة |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
