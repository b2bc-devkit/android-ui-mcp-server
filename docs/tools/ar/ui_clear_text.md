# ui_clear_text

مسح النص من حقل إدخال عبر محدد (واجهة UI أصلية أو DOM لـ WebView).

## الوصف

في **الوضع الأصلي**: يحدد الحقل عبر المحدد، ينقر عليه، يحدد كل النص، ويحذفه. إذا لم يطابق المحدد، يحاول تلقائيًا إيجاد `EditText` المُركّز حاليًا كحل بديل.

في **وضع WebView** (`webview: true`): يمسح النص في DOM لـ WebView المتصل باستخدام محدد CSS.

### صيغ المحددات (الوضع الأصلي)

| الصيغة | مثال |
|--------|---------|
| نص عادي (قيمة الحقل الحالية) | `Hello World` |
| معرف المورد | `@id:com.example:id/emailInput` |
| اسم الفئة | `@class:android.widget.EditText` |
| وصف المحتوى | `@desc:Email address` |
| XPath | `//node[@text='...']` |

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
