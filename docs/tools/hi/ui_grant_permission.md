# ui_grant_permission

सिस्टम डायलॉग या ADB के माध्यम से किसी ऐप को रनटाइम अनुमति प्रदान करें।

## विवरण

किसी ऐप को रनटाइम अनुमति प्रदान करने का प्रयास करता है। पहले दृश्यमान अनुमति डायलॉग में उपयुक्त बटन ढूँढकर क्लिक करने का प्रयास करता है। यदि कोई डायलॉग मौजूद नहीं है, तो `adb shell pm grant` पर फ़ॉलबैक करता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| package | string | ✓ | ऐप का पैकेज नाम, जैसे `com.example.myapp` |
| permission | string | ✓ | पूर्ण अनुमति नाम, जैसे `android.permission.CAMERA` |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```
<!-- TOOL_EXAMPLES_END -->
