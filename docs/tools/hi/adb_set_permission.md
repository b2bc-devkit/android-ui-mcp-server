# adb_set_permission

इंस्टॉल किए गए ऐप के लिए Android रनटाइम अनुमति प्रदान या रद्द करें।

## विवरण

आंतरिक रूप से `adb shell pm grant/revoke <package> <permission>` का उपयोग करता है। अनुमति ऐप के `AndroidManifest.xml` में घोषित होनी चाहिए। यह टूल केवल `dangerous`-प्रकार की अनुमतियों (रनटाइम अनुमतियों) के लिए काम करता है; सामान्य और सिग्नेचर अनुमतियाँ इस तरह बदली नहीं जा सकतीं।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| action | string | ✓ | अनुमति देने के लिए `grant`, अस्वीकार करने के लिए `revoke` |
| package | string | ✓ | ऐप का पैकेज नाम, जैसे `com.example.myapp` |
| permission | string | ✓ | पूर्ण अनुमति नाम, जैसे `android.permission.CAMERA` |
| serial | string |  | कई डिवाइस कनेक्टेड होने पर वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
