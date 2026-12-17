# pw_react_click

النقر على مكوّن React عبر حل شجرة fiber واستدعاء المعالج من `memoizedProps` مباشرة.

## الوصف

على عكس `pw_click`، تستخدم هذه الأداة مسار React fiber فقط — لا يتم إطلاق أي أحداث DOM. هذا هو النهج الموصى به لتطبيقات React 18+ حيث لا ينتشر إطلاق `MouseEvent` الاصطناعي عبر تفويض أحداث React على الحاوية الجذرية. تتجاوز الأداة شجرة fiber صعودًا من عنصر DOM المطابق للعثور على أقرب معالج في `memoizedProps` وتستدعيه بكائن حدث اصطناعي. تدعم العثور على العناصر بمحدد CSS أو بالنص الظاهر.

## المعاملات

| المعامل | النوع | مطلوب | افتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| selector | string | | — | محدد CSS للعثور على العنصر المستهدف. مطلوب إما `selector` أو `textContent` |
| textContent | string | | — | العثور على العنصر الأكثر تحديدًا الذي يحتوي نصه على هذه السلسلة. مفضل على `selector` للمكوّنات التي تفتقر لفئات CSS مستقرة |
| eventType | string | | click | نوع معالج حدث React للاستدعاء: `click`، `contextmenu`، أو `mousedown` |
| maxFiberDepth | number | | 15 | عدد مستويات الصعود في شجرة fiber للبحث عن المعالج |
| payload | object | | — | خصائص حدث اصطناعي إضافية للدمج (مثل `{ clientX: 100, clientY: 200 }`) |
| timeout | number | | 30000 | مهلة بالميلي ثانية لانتظار ظهور العنصر عند استخدام `selector` |
| timeoutMs | number | | 30000 | مهلة CDP RPC بالميلي ثانية |
| packageName | string | | — | اسم الحزمة الاختياري لتحديد WebView صريح |

## ملاحظات

- يتطلب اتصال WebView نشط (استخدم `ui_webview connect` أو أي أداة `pw_*` أولاً)
- مطلوب إما `selector` أو `textContent` (على الأقل واحد منهما)
- لا تُطلق أحداث DOM — يستدعي معالج React مباشرة من fiber
- موصى به لتطبيقات React 18+ حيث لا يعمل `pw_click` التقليدي
- يُرجع `success` و`foundAt` (عمق fiber) و`elementTag` و`handlerName`
- استخدم `textContent` للمكوّنات التي تفتقر لمحددات CSS مستقرة

## أمثلة

```json
{ "selector": "#submit-button" }
```

```json
{ "textContent": "Submit", "eventType": "click" }
```

```json
{ "selector": ".menu-item", "eventType": "contextmenu", "maxFiberDepth": 20 }
```
