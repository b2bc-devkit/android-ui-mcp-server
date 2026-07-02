# adb_app_logs

Android एप्लिकेशन से व्यापक, श्रेणीबद्ध लॉग प्राप्त करें।

## विवरण

कई स्रोतों से लॉग पुनर्प्राप्त करता है और उन्हें श्रेणियों में व्यवस्थित करता है: Java/Kotlin एप्लिकेशन लॉग, WebView/React Native/Capacitor JavaScript कंसोल लॉग, नेटिव C/C++ NDK लॉग, सिस्टम लॉग (ActivityManager, PackageManager), और क्रैश लॉग (FATAL EXCEPTIONS, ANR, नेटिव क्रैश)।

इंक्रीमेंटल पोलिंग (`incrementalMode`) का समर्थन करता है ताकि आपको केवल पिछली कॉल के बाद के लॉग मिलें — डुप्लिकेट प्रविष्टियों के बिना निरंतर निगरानी के लिए उपयोगी।

लॉग फ़िल्टरिंग पैकेज नाम से प्राप्त PID-आधारित फ़िल्टरिंग के साथ `adb logcat` का उपयोग करती है, यह सुनिश्चित करते हुए कि केवल लक्षित ऐप के लॉग लौटाए जाते हैं।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | डिफ़ॉल्ट | विवरण |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | एप्लिकेशन का पैकेज नाम, जैसे `com.example.myapp` |
| lines | number | | 200 | प्रति श्रेणी अधिकतम लॉग लाइनें |
| logLevel | string | | `DEBUG` | न्यूनतम स्तर: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Java/Kotlin एप्लिकेशन लॉग शामिल करें |
| includeWebViewLogs | boolean | | true | WebView/React Native JS कंसोल लॉग शामिल करें |
| includeNativeLogs | boolean | | true | नेटिव C/C++ NDK लॉग शामिल करें |
| includeSystemLogs | boolean | | true | ऐप से संबंधित सिस्टम लॉग शामिल करें |
| includeCrashLogs | boolean | | true | क्रैश लॉग और स्टैक ट्रेस शामिल करें |
| since | string | | — | केवल इस टाइमस्टैम्प के बाद के लॉग लौटाएं (जैसे `"MM-DD HH:MM:SS.mmm"`, या सापेक्ष जैसे `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | केवल इस पैकेज के लिए इस टूल की पिछली कॉल के बाद के लॉग लौटाएं |
| clearBuffer | boolean | | false | पढ़ने से पहले logcat बफर साफ़ करें |
| serial | string | | — | कई डिवाइस कनेक्टेड होने पर लक्षित डिवाइस सीरियल |

## टिप्पणियाँ

- यदि `includeWebViewLogs` और `includeAppLogs` दोनों सक्षम हैं तो WebView लॉग में डुप्लिकेट प्रविष्टियाँ हो सकती हैं।
- `incrementalMode` MCP सर्वर सत्र के जीवनकाल के लिए प्रति पैकेज अंतिम पोल टाइमस्टैम्प को इन-मेमोरी ट्रैक करता है।
- वन-शॉट ऐतिहासिक क्वेरी के लिए `since` का उपयोग करें; बार-बार पोलिंग लूप के लिए `incrementalMode` का उपयोग करें।

## उदाहरण

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
