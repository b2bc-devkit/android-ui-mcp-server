# ui_wait_for_activity

الانتظار حتى يصبح نشاط Android محدد هو النشاط في المقدمة.

## الوصف

يستعلم عن النشاط في المقدمة على فترات منتظمة حتى يطابق اسم النشاط المتوقع أو يتم بلوغ المهلة. مفيد للانتظار بعد حدث تنقل قبل التفاعل مع الشاشة الجديدة.

## المعاملات

<!-- TOOL_PARAMETERS_START -->
| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| activity | string | ✓ | اسم النشاط المراد الانتظار إليه، مثل `com.example.app/.MainActivity` أو فقط `.MainActivity` |
| serial | string |  | الرقم التسلسلي الاختياري للجهاز |
| timeoutMs | number |  | أقصى وقت انتظار بالمللي ثانية |
<!-- TOOL_PARAMETERS_END -->

## أمثلة

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
