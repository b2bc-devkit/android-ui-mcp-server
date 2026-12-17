# pw_react_click

النقر على مكوّن React عبر حل شجرة fiber واستدعاء المعالج من `memoizedProps` مباشرة.

## الوصف

على عكس `pw_click`، تستخدم هذه الأداة مسار React fiber فقط — لا يتم إطلاق أي أحداث DOM. هذا هو النهج الموصى به لتطبيقات React 18+ حيث لا ينتشر إطلاق `MouseEvent` الاصطناعي عبر تفويض أحداث React على الحاوية الجذرية. تتجاوز الأداة شجرة fiber صعودًا من عنصر DOM المطابق للعثور على أقرب معالج في `memoizedProps` وتستدعيه بكائن حدث اصطناعي. تدعم العثور على العناصر بمحدد CSS أو بالنص الظاهر.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | ✓ | محدد CSS للعثور على العنصر المستهدف. مطلوب إما `selector` أو `textContent` |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
<!-- TOOL_PARAMETERS_END -->

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- مطلوب إما `selector` أو `textContent` (على الأقل واحد منهما)
- لا تُطلق أحداث DOM — يستدعي معالج React مباشرة من fiber
- موصى به لتطبيقات React 18+ حيث لا يعمل `pw_click` التقليدي
- يُرجع `success` و`foundAt` (عمق fiber) و`elementTag` و`handlerName`
- استخدم `textContent` للمكوّنات التي تفتقر لمحددات CSS مستقرة

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
