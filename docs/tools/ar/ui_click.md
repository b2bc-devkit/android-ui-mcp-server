# ui_click

النقر على عنصر UI على جهاز Android.

## الوصف

ينقر على عنصر UI محدد بمحدد XPath، أو ينقر عند إحداثيات شاشة محددة. تُقيّم محددات XPath مقابل تفريغ التسلسل الهرمي لـ UIAutomator2 الحي.

### أنماط XPath الشائعة

| النمط | مثال |
|---------|---------|
| بالنص | `//node[@text='Button Text']` |
| بمعرف المورد | `//node[@resource-id='com.example:id/submit']` |
| بالفئة | `//node[@class='android.widget.Button']` |
| بـ content-desc | `//node[@content-desc='Menu']` |
| مُركّب | `//node[@class='android.widget.Button' and @text='OK']` |
| يحتوي على نص | `//node[contains(@text, 'Hello')]` |

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
| x | number |  | إحداثية X للنقر المباشر |
| xpath | string |  | محدد XPath لإيجاد العنصر |
| y | number |  | إحداثية Y للنقر المباشر |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
