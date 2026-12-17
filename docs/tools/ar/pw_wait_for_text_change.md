# pw_wait_for_text_change

الانتظار حتى يطابق نص العنصر شروط contains/notContains.

## الوصف

يستطلع نص عنصر في WebView المتصل بشكل متكرر حتى يحقق شرط التضمين أو عدم التضمين أو تنتهي المهلة. يتحقق من `containsText` (النص يجب أن يتضمن السلسلة) و`notContainsText` (النص يجب ألا يتضمن السلسلة). مفيدة للانتظار حتى تتغير حالة واجهة المستخدم بشكل غير متزامن قبل المتابعة.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| originalText | string | ✓ | — | المحتوى النصي الأصلي للمقارنة |
| selector | string | ✓ | — | محدد العنصر المستهدف لمراقبة النص |
| serial | string |  | — | الرقم التسلسلي الاختياري للجهاز |
| timeoutMs | number |  | `5000` | الحد الأقصى لوقت الانتظار بالميلي ثانية |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- مطلوب `timeoutMs` — الحد الأقصى لوقت الانتظار
- استخدم `containsText` و/أو `notContainsText` لتحديد شروط التوقف
- يُرجع `matched` (是否 تطابق) و`elapsedMs` و`currentText`
- القيمة الافتراضية لـ `selector` هي `body`

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button",
  "originalText": "Loading"
}
```
<!-- TOOL_EXAMPLES_END -->
