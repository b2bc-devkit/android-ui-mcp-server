# ui_get_element_bounds

الحصول على مربع الإحاطة والإحداثيات المركزية لعنصر UI.

## الوصف

يبحث في التسلسل الهرمي لـ UI عن عنصر مطابق للمعايير المعطاة ويُرجع حدوده على الشاشة (`left`، `top`، `right`، `bottom`) والإحداثيات المركزية (`centerX`، `centerY`).

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
| xpath | string | ✓ | XPath خام، مثل `//node[@text="OK"]` |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
