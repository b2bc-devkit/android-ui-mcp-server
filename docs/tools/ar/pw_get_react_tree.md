# pw_get_react_tree

الحصول على شجرة مكوّنات React من WebView المتصل.

## الوصف

يجتاز شجرة React Fiber عبر محرك أتمتة Playwright المُحقن ويُرجع تمثيل JSON للتسلسل الهرمي للمكوّنات. مفيد لفحص بنية مكوّنات React والخصائص والحالة في تطبيقات Android الهجينة أو المبنية على React.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | ✓ | محدد CSS للعنصر المراد فحصه |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- يتطلب أن يستخدم التطبيق React في WebView
- قد تستغرق الأشجار الكبيرة وقتًا أطول للتسلسل — زيّد `timeoutMs` وفقًا لذلك
- استخدم `pw_select_react_component` للتفاعل بعد ذلك مع مكوّن محدد

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
