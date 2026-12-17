# ui_input_text

كتابة نص في حقل الإدخال المُركّز أو المحدد حاليًا.

## الوصف

يُرسل إدخال نص إلى الجهاز. يمكن استهداف عنصر محدد بمحدد، أو الكتابة في الحقل المُركّز حاليًا إذا لم يُعطَ محدد.

يدعم إدخال Android الأصلي وإدخال DOM لـ WebView. في وضع WebView، يضبط سمة القيمة ويُرسل أحداث input/change.

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| text | string | ✓ | النص للكتابة |
| selector | string | | محدد XPath (أصلي) أو محدد CSS (WebView) للتركيز قبل الكتابة |
| webview | boolean | | إذا كان `true`، الكتابة في عنصر DOM لـ WebView |
| serial | string | | الرقم التسلسلي الاختياري للجهاز |

## أمثلة

الكتابة في حقل مُركّز:
```json
{ "text": "hello@example.com" }
```

استهداف عنصر محدد:
```json
{
  "text": "hello@example.com",
  "selector": "//node[@resource-id='com.example:id/emailField']"
}
```

الكتابة في WebView:
```json
{ "text": "search query", "selector": "#search-input", "webview": true }
```
