# adb_set_permission

इंस्टॉल किए गए ऐप के लिए Android रनटाइम अनुमति प्रदान या रद्द करें।

## विवरण

आंतरिक रूप से `adb shell pm grant/revoke <package> <permission>` का उपयोग करता है। अनुमति ऐप के `AndroidManifest.xml` में घोषित होनी चाहिए। यह टूल केवल `dangerous`-प्रकार की अनुमतियों (रनटाइम अनुमतियों) के लिए काम करता है; सामान्य और सिग्नेचर अनुमतियाँ इस तरह बदली नहीं जा सकतीं।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | डिफ़ॉल्ट | विवरण |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | ऐप का पैकेज नाम, जैसे `com.example.myapp` |
| permission | string | ✓ | — | पूर्ण अनुमति नाम, जैसे `android.permission.CAMERA` |
| action | string | | `grant` | अनुमति देने के लिए `grant`, अस्वीकार करने के लिए `revoke` |
| serial | string | | — | कई डिवाइस कनेक्टेड होने पर वैकल्पिक डिवाइस सीरियल |

## उदाहरण

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
