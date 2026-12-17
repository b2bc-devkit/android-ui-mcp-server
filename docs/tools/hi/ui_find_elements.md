# ui_find_elements

वर्तमान व्यू पदानुक्रम में दिए गए मानदंड से मैच करने वाले सभी UI एलिमेंट ढूँढें।

## विवरण

UIAutomator2 UI पदानुक्रम (या WebView DOM) में एक या अधिक मानदंड से मैच करने वाले एलिमेंट खोजता है। XPath, क्लास नाम, टेक्स्ट, रिसोर्स ID, कंटेंट डिस्क्रिप्शन, पैकेज नाम, और क्लिक करने योग्यता फ़िल्टर का समर्थन करता है।

जब `webview: true` हो, तो CSS सिलेक्टर का उपयोग करके कनेक्टेड WebView DOM को क्वेरी करता है।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| xpath | string | | रॉ XPath एक्सप्रेशन। एलिमेंट `<node>` टैग हैं: `//node[@class="..."]` |
| className | string | | Android क्लास नाम, जैसे `android.widget.Button` |
| text | string | | सटीक टेक्स्ट मैच |
| textContains | string | | आंशिक टेक्स्ट मैच (सबस्ट्रिंग) |
| resourceId | string | | रिसोर्स ID, जैसे `com.example:id/submit` |
| contentDesc | string | | कंटेंट डिस्क्रिप्शन / एक्सेसिबिलिटी लेबल |
| packageName | string | | पैकेज नाम फ़िल्टर, जैसे `com.example.app` |
| clickable | boolean | | केवल क्लिक करने योग्य एलिमेंट लौटाएँ |
| maxResults | number | | अधिकतम एलिमेंट लौटाने के लिए (डिफ़ॉल्ट: 50) |
| webview | boolean | | नेटिव UI के बजाय कनेक्टेड WebView DOM में खोजें |
| cssSelector | string | | WebView मोड के लिए CSS सिलेक्टर (`webview: true` होने पर उपयोग किया जाता है) |
| serial | string | | वैकल्पिक डिवाइस सीरियल (केवल नेटिव UI मोड) |

## उदाहरण

सभी बटन ढूँढें:
```json
{ "className": "android.widget.Button" }
```

टेक्स्ट द्वारा ढूँढें:
```json
{ "text": "Login" }
```

WebView में CSS द्वारा ढूँढें:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
