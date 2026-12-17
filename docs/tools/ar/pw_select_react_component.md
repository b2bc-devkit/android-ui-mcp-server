# pw_select_react_component

تحديد مكوّن React في WebView باستخدام محدد react=.

## الوصف

يبحث ويحدد مكوّن React في WebView المتصل باستخدام صيغة محدد `react=` الخاصة بـ Playwright. يُرجع معلومات حول نسخة المكوّن وخصائصه وعقدة DOM. مفيد كخطوة أولى قبل التفاعل مع عناصر React المحددة.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | ✓ | محدد بنمط Playwright |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- أسماء المكوّنات حساسة لحالة الأحرف
- مرشحات الخصائص (`[prop=value]`) اختيارية
- استخدم `pw_get_react_tree` أولاً لاكتشاف أسماء المكوّنات

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
