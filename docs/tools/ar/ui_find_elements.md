# ui_find_elements

إيجاد جميع عناصر UI المطابقة لمعايير معينة في التسلسل الهرمي للعرض الحالي.

## الوصف

يبحث في التسلسل الهرمي لـ UIAutomator2 (أو DOM لـ WebView) عن عناصر مطابقة لمعيار واحد أو أكثر. يدعم تصفية XPath واسم الفئة والنص ومعرف المورد ووصف المحتوى واسم الحزمة وقابلية النقر.

عند `webview: true`، يستعلم عن DOM لـ WebView المتصل باستخدام محدد CSS.

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| xpath | string | | تعبير XPath خام. العناصر هي وسوم `<node>`: `//node[@class="..."]` |
| className | string | | اسم فئة Android، مثل `android.widget.Button` |
| text | string | | مطابقة نص دقيقة |
| textContains | string | | مطابقة نص جزئية (سلسلة فرعية) |
| resourceId | string | | معرف المورد، مثل `com.example:id/submit` |
| contentDesc | string | | وصف المحتوى / تسمية الوصول |
| packageName | string | | تصفية اسم الحزمة، مثل `com.example.app` |
| clickable | boolean | | إرجاع العناصر القابلة للنقر فقط |
| maxResults | number | | الحد الأقصى للعناصر المراد إرجاعها (افتراضي: 50) |
| webview | boolean | | البحث في DOM لـ WebView المتصل بدلاً من واجهة UI الأصلية |
| cssSelector | string | | محدد CSS لوضع WebView (يُستخدم عند `webview: true`) |
| serial | string | | الرقم التسلسلي الاختياري للجهاز (وضع UI الأصلي فقط) |

## أمثلة

إيجاد جميع الأزرار:
```json
{ "className": "android.widget.Button" }
```

إيجاد بالنص:
```json
{ "text": "Login" }
```

إيجاد في WebView بـ CSS:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
