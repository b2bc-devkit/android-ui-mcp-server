# ui_get_element_bounds

किसी UI एलिमेंट का बाउंडिंग बॉक्स और सेंटर निर्देशांक प्राप्त करें।

## विवरण

UI पदानुक्रम में दिए गए मानदंड से मैच करने वाले एलिमेंट को खोजता है और उसके स्क्रीन बाउंड्स (`left`, `top`, `right`, `bottom`) और सेंटर निर्देशांक (`centerX`, `centerY`) लौटाता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
| xpath | string | ✓ | रॉ XPath, जैसे `//node[@text="OK"]` |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
