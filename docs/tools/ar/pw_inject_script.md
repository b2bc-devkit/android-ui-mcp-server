# pw_inject_script

حقن وتنفيذ JavaScript في WebView المتصل عبر Chrome DevTools Protocol.

## الوصف

ينفذ تعليمات JavaScript برمجية عشوائية في سياق صفحة WebView باستخدام `Runtime.evaluate` الخاص بـ CDP. يدعم `await` للعمليات غير المتزامنة. على عكس `pw_eval`، يُنفذ السكربت مباشرة دون تغليف IIFE، مما يمنح تحكمًا كاملاً في سياق التنفيذ.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| script | string | ✓ | — | تعليمات JavaScript برمجية للتنفيذ. يمكن استخدام `await` |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح عند وجود WebViews متعددة |

## ملاحظات

- يعمل السكربت في سياق صفحة WebView مع الوصول إلى `window`، `document`، إلخ.
- يدعم `await` في المستوى الأعلى (يتعامل CDP مع التقييم غير المتزامن)
- تُسلسل القيمة المُرجعة وتُعاد كنتيجة

## أمثلة

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
