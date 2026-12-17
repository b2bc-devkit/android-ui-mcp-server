# ui_get_element_bounds

किसी UI एलिमेंट का बाउंडिंग बॉक्स और सेंटर निर्देशांक प्राप्त करें।

## विवरण

UI पदानुक्रम में दिए गए मानदंड से मैच करने वाले एलिमेंट को खोजता है और उसके स्क्रीन बाउंड्स (`left`, `top`, `right`, `bottom`) और सेंटर निर्देशांक (`centerX`, `centerY`) लौटाता है।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| className | string | | Android क्लास नाम, जैसे `android.widget.Button` |
| text | string | | सटीक टेक्स्ट मैच |
| resourceId | string | | रिसोर्स ID, जैसे `com.example:id/submit` |
| contentDesc | string | | कंटेंट डिस्क्रिप्शन / एक्सेसिबिलिटी लेबल |
| packageName | string | | पैकेज नाम फ़िल्टर |
| xpath | string | | रॉ XPath, जैसे `//node[@text="OK"]` |
| serial | string | | वैकल्पिक डिवाइस सीरियल |

कम से कम एक फ़िल्टर मानदंड प्रदान किया जाना चाहिए।

## उदाहरण

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
