# pw_poll_eval

تشغيل `pw_eval` بشكل متكرر حتى يتحقق شرط التوقف أو الوصول إلى الحد الأقصى للتكرارات.

## الوصف

ينفّذ تعبير JavaScript في WebView المتصل بشكل متكرر، ويتحقق من شرط توقف بعد كل تكرار باستخدام متغير محلي `result` يحمل نتيجة التكرار الحالي. يتوقف عند تحقق الشرط أو الوصول إلى `maxIterations`. يدعم إرجاع جميع نتائج التكرارات أو الأخيرة فقط. مفيد للانتظار حتى يصبح عنصر متاحًا أو تتغير قيمة بشكل غير متزامن.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | تعبير JavaScript يُنفّذ في كل تكرار |
| stopCondition | string | ✓ | — | تعبير JavaScript منطقي يُقيّم مع المتغير المحلي `result` من التكرار الحالي |
| maxIterations | number | ✓ | — | الحد الأقصى لعدد تكرارات الاستطلاع |
| intervalMs | number | ✓ | — | التأخير بين التكرارات بالميلي ثانية |
| returnAll | boolean | | false | عند `true` يُرجع جميع نتائج التكرارات؛ وإلا النتيجة الأخيرة فقط |
| timeoutMs | number | | 30000 | مهلة RPC لكل تكرار بالميلي ثانية |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- شرط التوقف يُقيّم مع المتغير `result` المتاح كمتغير محلي
- استخدم `returnAll` لجمع جميع نتائج التكرارات للتحليل
- `timeoutMs` ينطبق على كل تكرار فردى، وليس على العملية بأكملها

## أمثلة

```json
{ "expression": "document.querySelector('#status')?.textContent", "stopCondition": "result && result.includes('Done')", "maxIterations": 10, "intervalMs": 2000 }
```

```json
{ "expression": "document.title", "stopCondition": "result === 'Ready'", "maxIterations": 5, "intervalMs": 1000, "returnAll": true }
```
