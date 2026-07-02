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

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| selector | string | (أو x/y) | محدد XPath لإيجاد العنصر |
| x | number | (أو selector) | إحداثية X للنقر المباشر |
| y | number | (أو selector) | إحداثية Y للنقر المباشر |
| serial | string | | الرقم التسلسلي الاختياري للجهاز |

## أمثلة

```json
{ "selector": "//node[@text='Login']" }
```

```json
{ "x": 540, "y": 960 }
```
