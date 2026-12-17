# pw_select_react_component

تحديد مكوّن React في WebView باستخدام محدد react=.

## الوصف

يبحث ويحدد مكوّن React في WebView المتصل باستخدام صيغة محدد `react=` الخاصة بـ Playwright. يُرجع معلومات حول نسخة المكوّن وخصائصه وعقدة DOM. مفيد كخطوة أولى قبل التفاعل مع عناصر React المحددة.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| query | string | ✓ | — | استعلام محدد React بالصيغة `react=ComponentName[prop=value]` |
| timeoutMs | number | | 30000 | مهلة CDP RPC بالميلي ثانية |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## ملاحظات

- أسماء المكوّنات حساسة لحالة الأحرف
- مرشحات الخصائص (`[prop=value]`) اختيارية
- استخدم `pw_get_react_tree` أولاً لاكتشاف أسماء المكوّنات

## أمثلة

```json
{ "query": "react=Button" }
```

```json
{ "query": "react=ListItem[active=true]" }
```
