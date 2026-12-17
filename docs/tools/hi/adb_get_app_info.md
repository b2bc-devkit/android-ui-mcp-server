# adb_get_app_info

इंस्टॉल किए गए Android ऐप के बारे में विस्तृत जानकारी प्राप्त करें।

## विवरण

वर्ज़न नाम, वर्ज़न कोड, इंस्टॉल पाथ, डेटा डायरेक्टरी, स्प्लिट APK, और घोषित अनुमतियाँ लौटाता है। यह आंतरिक रूप से `adb shell dumpsys package` और `adb shell pm path` का उपयोग करता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| package | string | ✓ | ऐप पैकेज नाम, जैसे `com.example.myapp` |
| serial | string |  | कई डिवाइस कनेक्टेड होने पर वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
