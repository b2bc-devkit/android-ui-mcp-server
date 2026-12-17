# ui_webview

Chrome DevTools Protocol (CDP) का उपयोग करके WebView कंटेंट के साथ इंटरैक्ट करें।

## विवरण

Android WebView के अंदर वेब कंटेंट को स्वचालित करने के लिए मल्टी-कमांड इंटरफ़ेस प्रदान करता है। पैकेज नाम द्वारा किसी विशिष्ट WebView से कनेक्ट करने, JavaScript निष्पादित करने, DOM एलिमेंट क्वेरी करने, नेविगेट करने, स्क्रीनशॉट लेने, और कंसोल लॉग पढ़ने का समर्थन करता है।

यह टूल उस वेब कंटेंट का स्वचालन सक्षम बनाता है जो मानक UIAutomator के माध्यम से एक्सेस नहीं किया जा सकता, जिसमें हाइब्रिड ऐप्स, इन-ऐप ब्राउज़र, React Native, Cordova, और अन्य वेब-आधारित UI फ़्रेमवर्क शामिल हैं।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| command | string | ✓ | इनमें से एक: `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog` |
| limit | number |  | `getConsoleLog` के लिए हाल की लॉग लाइनों की संख्या |
| packageName | string |  | `connect` के लिए पैकेज नाम। न दिए जाने पर पहला उपलब्ध WebView स्वचालित रूप से कनेक्ट होता है |
| script | string |  | `evaluate` के लिए JavaScript कोड |
| selector | string |  | `querySelector` / `click` के लिए CSS सिलेक्टर |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
| text | string |  | `type` / `findByText` के लिए टेक्स्ट |
| url | string |  | `navigate` के लिए URL |
<!-- TOOL_PARAMETERS_END -->

## कमांड

| कमांड | विवरण |
|---------|-------------|
| `list` | डिबगिंग के लिए सभी उपलब्ध WebView सूचीबद्ध करें |
| `connect` | किसी विशिष्ट WebView से कनेक्ट करें (पैकेज नाम द्वारा) |
| `disconnect` | वर्तमान WebView से डिस्कनेक्ट करें |
| `querySelector` | CSS सिलेक्टर द्वारा एलिमेंट ढूँढें |
| `click` | CSS सिलेक्टर द्वारा एलिमेंट पर क्लिक करें |
| `type` | फ़ोकस्ड एलिमेंट में टेक्स्ट टाइप करें |
| `evaluate` | JavaScript निष्पादित करें और परिणाम लौटाएँ |
| `getText` | पेज से सभी टेक्स्ट कंटेंट प्राप्त करें |
| `findByText` | विशिष्ट टेक्स्ट वाले एलिमेंट ढूँढें |
| `screenshot` | WebView कंटेंट का स्क्रीनशॉट लें |
| `getSource` | पेज का पूर्ण HTML सोर्स प्राप्त करें |
| `navigate` | किसी URL पर नेविगेट करें |
| `getConsoleLog` | कैप्चर किए गए कंसोल लॉग प्रविष्टियाँ प्राप्त करें |
| `clearConsoleLog` | कंसोल लॉग बफ़र साफ़ करें |

## उदाहरण

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
