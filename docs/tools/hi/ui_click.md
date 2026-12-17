# ui_click

Android डिवाइस पर किसी UI एलिमेंट पर क्लिक करें।

## विवरण

XPath सिलेक्टर द्वारा पहचाने गए UI एलिमेंट पर क्लिक करता है, या विशिष्ट स्क्रीन निर्देशांक पर टैप करता है। XPath सिलेक्टर लाइव UIAutomator2 UI पदानुक्रम डंप के विरुद्ध मूल्यांकन किए जाते हैं।

### सामान्य XPath पैटर्न

| पैटर्न | उदाहरण |
|---------|---------|
| टेक्स्ट द्वारा | `//node[@text='Button Text']` |
| रिसोर्स ID द्वारा | `//node[@resource-id='com.example:id/submit']` |
| क्लास द्वारा | `//node[@class='android.widget.Button']` |
| content-desc द्वारा | `//node[@content-desc='Menu']` |
| संयुक्त | `//node[@class='android.widget.Button' and @text='OK']` |
| टेक्स्ट समावेशन | `//node[contains(@text, 'Hello')]` |

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
| x | number |  | सीधे टैप के लिए X निर्देशांक |
| xpath | string |  | एलिमेंट ढूँढने के लिए XPath सिलेक्टर |
| y | number |  | सीधे टैप के लिए Y निर्देशांक |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
