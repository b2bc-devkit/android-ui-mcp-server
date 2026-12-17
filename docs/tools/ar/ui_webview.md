# ui_webview

التفاعل مع محتوى WebView باستخدام Chrome DevTools Protocol (CDP).

## الوصف

يوفر واجهة متعددة الأوامر لأتمتة محتوى الويب داخل WebViews على Android. يدعم الاتصال بـ WebView محدد بواسطة اسم الحزمة، وتنفيذ JavaScript، والاستعلام عن عناصر DOM، والتنقل، والتقاط لقطات الشاشة، وقراءة سجلات وحدة التحكم.

تُمكّن هذه الأداة من أتمتة محتوى الويب الذي لا يمكن الوصول إليه عبر UIAutomator القياسي، بما في ذلك التطبيقات الهجينة، والمتصفحات داخل التطبيق، و React Native، و Cordova، وأطر عمل واجهة المستخدم الأخرى القائمة على الويب.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| command | string | ✓ | أحد: `list`، `connect`، `disconnect`، `querySelector`، `click`، `type`، `evaluate`، `getText`، `findByText`، `screenshot`، `getSource`، `navigate`، `getConsoleLog`، `clearConsoleLog` |
| limit | number |  | عدد أسطر السجل الحديثة لـ `getConsoleLog` |
| packageName | string |  | اسم الحزمة لـ `connect`. إذا تم حذفه، يتم الاتصال بأول WebView متاح تلقائياً |
| script | string |  | كود JavaScript لـ `evaluate` |
| selector | string |  | محدد CSS لـ `querySelector` / `click` |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
| text | string |  | النص لـ `type` / `findByText` |
| url | string |  | URL لـ `navigate` |
<!-- TOOL_PARAMETERS_END -->

## الأوامر

| الأمر | الوصف |
|---------|-------------|
| `list` | سرد جميع WebViews المتاحة للتصحيح |
| `connect` | الاتصال بـ WebView محدد (بواسطة اسم الحزمة) |
| `disconnect` | قطع الاتصال بـ WebView الحالي |
| `querySelector` | البحث عن عنصر بواسطة محدد CSS |
| `click` | النقر على عنصر بواسطة محدد CSS |
| `type` | كتابة نص في العنصر الذي يحمل التركيز |
| `evaluate` | تنفيذ JavaScript وإرجاع النتيجة |
| `getText` | الحصول على جميع محتوى النص من الصفحة |
| `findByText` | البحث عن عناصر تحتوي على نص محدد |
| `screenshot` | التقاط لقطة شاشة لمحتوى WebView |
| `getSource` | الحصول على مصدر HTML الكامل للصفحة |
| `navigate` | الانتقال إلى URL |
| `getConsoleLog` | الحصول على إدخالات سجل وحدة التحكم الملتقطة |
| `clearConsoleLog` | مسح مخزن سجل وحدة التحكم |

## أمثلة

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
