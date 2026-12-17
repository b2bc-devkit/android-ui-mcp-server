# adb_start_activity

`adb shell am start` के माध्यम से Android Activity प्रारंभ करें।

## विवरण

स्पष्ट (कंपोनेंट) या अस्पष्ट (एक्शन/डेटा) इंटेंट का उपयोग करके एक Activity लॉन्च करता है। इंटेंट एक्स्ट्रा (स्ट्रिंग, इंटीजर, बूलियन), इंटेंट फ्लैग्स, और Activity के पूरी तरह लॉन्च होने तक प्रतीक्षा का समर्थन करता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| action | string |  | इंटेंट एक्शन, जैसे `android.intent.action.VIEW`। अकेले या `packageName`/`activity` के साथ उपयोग करें। |
| component | string | ✓ | कॉम्पोनेंट नाम, जैसे 'com.example/.MainActivity' |
| data | string |  | इंटेंट डेटा URI, जैसे `https://example.com` या `package:com.example.app`। |
| serial | string |  | कई डिवाइस कनेक्टेड होने पर वैकल्पिक डिवाइस सीरियल। |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "component": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
