# ui_get_element_bounds

الحصول على مربع الإحاطة والإحداثيات المركزية لعنصر UI.

## الوصف

يبحث في التسلسل الهرمي لـ UI عن عنصر مطابق للمعايير المعطاة ويُرجع حدوده على الشاشة (`left`، `top`، `right`، `bottom`) والإحداثيات المركزية (`centerX`، `centerY`).

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| className | string | | اسم فئة Android، مثل `android.widget.Button` |
| text | string | | مطابقة نص دقيقة |
| resourceId | string | | معرف المورد، مثل `com.example:id/submit` |
| contentDesc | string | | وصف المحتوى / تسمية الوصول |
| packageName | string | | تصفية اسم الحزمة |
| xpath | string | | XPath خام، مثل `//node[@text="OK"]` |
| serial | string | | الرقم التسلسلي الاختياري للجهاز |

يجب توفير معيار تصفية واحد على الأقل.

## أمثلة

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
