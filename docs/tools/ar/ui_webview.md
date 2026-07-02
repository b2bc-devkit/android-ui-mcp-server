# ui_webview

التفاعل مع محتوى WebView باستخدام Chrome DevTools Protocol (CDP).

## الوصف

يوفر واجهة متعددة الأوامر لأتمتة محتوى الويب داخل WebViews على Android. يدعم الاتصال بـ WebView محدد بواسطة اسم الحزمة، وتنفيذ JavaScript، والاستعلام عن عناصر DOM، والتنقل، والتقاط لقطات الشاشة، وقراءة سجلات وحدة التحكم.

تُمكّن هذه الأداة من أتمتة محتوى الويب الذي لا يمكن الوصول إليه عبر UIAutomator القياسي، بما في ذلك التطبيقات الهجينة، والمتصفحات داخل التطبيق، و React Native، و Cordova، وأطر عمل واجهة المستخدم الأخرى القائمة على الويب.

## المعاملات

| المعامل | النوع | مطلوب | الافتراضي | الوصف |
|-----------|------|----------|---------|-------------|
| command | string | ✓ | — | أحد: `list`، `connect`، `disconnect`، `querySelector`، `click`، `type`، `evaluate`، `getText`، `findByText`، `screenshot`، `getSource`، `navigate`، `getConsoleLog`، `clearConsoleLog` |
| packageName | string | | — | اسم الحزمة لـ `connect`. إذا تم حذفه، يتم الاتصال بأول WebView متاح تلقائياً |
| selector | string | | — | محدد CSS لـ `querySelector` / `click` |
| text | string | | — | النص لـ `type` / `findByText` |
| script | string | | — | كود JavaScript لـ `evaluate` |
| url | string | | — | URL لـ `navigate` |
| lines | number | | 100 | عدد أسطر السجل الحديثة لـ `getConsoleLog` |
| serial | string | | — | الرقم التسلسلي الاختياري للجهاز |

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
