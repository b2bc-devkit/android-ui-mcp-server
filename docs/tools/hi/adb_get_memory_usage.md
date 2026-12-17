# adb_get_memory_usage

Android ऐप के लिए मेमोरी उपयोग आँकड़े प्राप्त करें।

## विवरण

PSS (Proportional Set Size) ब्रेकडाउन लौटाता है जिसमें नेटिव हीप, Dalvik हीप, ग्राफ़िक्स, स्टैक, और कुल मेमोरी शामिल हैं। सभी मान किलोबाइट्स में हैं।

यह आंतरिक रूप से `adb shell dumpsys meminfo <packageName>` का उपयोग करता है।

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
