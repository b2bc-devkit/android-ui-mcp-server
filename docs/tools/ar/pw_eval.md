# pw_eval

تقييم تعبير JavaScript في سياق WebView المتصل.

## الوصف

ينفذ JavaScript داخل WebView عبر محرك أتمتة Playwright المُحقن. تُمرر قيم التعبير الواحد كما هي. تُغلّف تلقائيًا التعليمات البرمجية متعددة العبارات أو التعليمات البرمجية التي تحتوي على تعريفات متغيرات (`var`/`let`/`const`) أو عبارات `return` في IIFE (`(function(){...})()`)، ما لم يبدأ التعبير بالفعل بواحدة.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | تعبير JavaScript للتقييم |
| timeoutMs | number | | 30000 | مهلة CDP RPC بالميلي ثانية. زيّدها للسكربتات التي تُنتج نتائج ببطء |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## ملاحظات

- تُسلسل القيمة المُرجعة إلى JSON
- استخدم `pw_inject_script` للسكربتات الأكثر تعقيدًا التي تحتاج إلى `await` في المستوى الأعلى
- التغليف التلقائي بـ IIFE يتعامل مع معظم حالات التعليمات متعددة العبارات تلقائيًا

## أمثلة

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
