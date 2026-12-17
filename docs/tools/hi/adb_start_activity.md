# adb_start_activity

`adb shell am start` के माध्यम से Android Activity प्रारंभ करें।

## विवरण

स्पष्ट (कंपोनेंट) या अस्पष्ट (एक्शन/डेटा) इंटेंट का उपयोग करके एक Activity लॉन्च करता है। इंटेंट एक्स्ट्रा (स्ट्रिंग, इंटीजर, बूलियन), इंटेंट फ्लैग्स, और Activity के पूरी तरह लॉन्च होने तक प्रतीक्षा का समर्थन करता है।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| packageName | string | (या action) | ऐप पैकेज नाम, जैसे `com.example.myapp`। `action` सेट न होने पर आवश्यक। |
| activity | string | | Activity क्लास नाम, जैसे `.MainActivity` या `com.example.app.MainActivity`। कंपोनेंट बनाने के लिए `packageName` के साथ मिलाया जाता है। |
| action | string | | इंटेंट एक्शन, जैसे `android.intent.action.VIEW`। अकेले या `packageName`/`activity` के साथ उपयोग करें। |
| data | string | | इंटेंट डेटा URI, जैसे `https://example.com` या `package:com.example.app`। |
| extras | object | | स्ट्रिंग एक्स्ट्रा के रूप में पास करने के लिए की-वैल्यू जोड़े। नंबर `--ei` के रूप में, बूलियन `--ez` के रूप में पास किए जाते हैं। |
| flags | string | | हेक्स के रूप में इंटेंट फ्लैग्स, जैसे `0x10000000` (FLAG_ACTIVITY_NEW_TASK)। |
| waitForLaunch | boolean | | यदि `true`, तो `-W` फ्लैग शामिल करें ताकि कमांड Activity के पूरी तरह लॉन्च होने तक प्रतीक्षा करे। |
| serial | string | | कई डिवाइस कनेक्टेड होने पर वैकल्पिक डिवाइस सीरियल। |

## उदाहरण

एक विशिष्ट Activity खोलें:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

URL खोलें:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

ऐप सेटिंग्स खोलें:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

एक्स्ट्रा पास करें:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
