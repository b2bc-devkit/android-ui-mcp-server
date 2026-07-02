# pw_wait_for_text_change

الانتظار حتى يطابق نص العنصر شروط contains/notContains.

## الوصف

يستطلع نص عنصر في WebView المتصل بشكل متكرر حتى يحقق شرط التضمين أو عدم التضمين أو تنتهي المهلة. يتحقق من `containsText` (النص يجب أن يتضمن السلسلة) و`notContainsText` (النص يجب ألا يتضمن السلسلة). مفيدة للانتظار حتى تتغير حالة واجهة المستخدم بشكل غير متزامن قبل المتابعة.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| selector | string | | body | محدد العنصر المستهدف لمراقبة النص |
| containsText | string | | — | الانتظار حتى يتضمن النص هذه السلسلة |
| notContainsText | string | | — | الانتظار حتى لا يتضمن النص هذه السلسلة بعد |
| timeoutMs | number | ✓ | — | الحد الأقصى لوقت الانتظار بالميلي ثانية |
| pollIntervalMs | number | | 3000 | فاصل الاستطلاع بالميلي ثانية |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- مطلوب `timeoutMs` — الحد الأقصى لوقت الانتظار
- استخدم `containsText` و/أو `notContainsText` لتحديد شروط التوقف
- يُرجع `matched` (是否 تطابق) و`elapsedMs` و`currentText`
- القيمة الافتراضية لـ `selector` هي `body`

## أمثلة

```json
{ "selector": "#status", "containsText": "Success", "timeoutMs": 30000 }
```

```json
{ "selector": "#loading", "notContainsText": "Loading", "timeoutMs": 15000, "pollIntervalMs": 1000 }
```
