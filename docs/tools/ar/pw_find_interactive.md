# pw_find_interactive

البحث عن العناصر التفاعلية مع بيانات وصفية اختيارية لمعالجات React.

## الوصف

يمسح DOM في WebView المتصل للعثور على العناصر التفاعلية (أزرار، حقول إدخال، روابط، عناصر ذات أدوار أو معالجات نقر). لكل عنصر، يُرجع الوسم والنص ومحدد CSS والمستطيل وما إذا كان يحمل معالج React ونوع المعالج. يدعم تصفية النتائج حسب نوع العنصر.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| filter | string | | all | تصفية نوع العناصر التفاعلية: `buttons`، `inputs`، `links`، `context-menu-targets`، `all` |
| timeoutMs | number | | 30000 | مهلة CDP RPC بالميلي ثانية |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- يكتشف معالجات React مثل `onClick` و`onContextMenu` و`onMouseDown` و`onChange` و`onInput`
- يُرجع حتى 300 عنصر كحد أقصى
- استخدم `filter` لتضييق النتائج لنوع عنصر محدد

## أمثلة

```json
{ "filter": "buttons" }
```

```json
{ "filter": "context-menu-targets", "timeoutMs": 60000 }
```
