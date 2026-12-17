# adb_broadcast_intent

`adb shell am broadcast` के माध्यम से Android ब्रॉडकास्ट इंटेंट भेजें।

## विवरण

किसी ऐप या संपूर्ण सिस्टम को ब्रॉडकास्ट इंटेंट भेजता है। सिस्टम इवेंट ट्रिगर करने, ब्रॉडकास्ट रिसीवर का परीक्षण करने, या इंटेंट के माध्यम से उजागर छिपी हुई कार्यक्षमता को लागू करने के लिए उपयोगी।

स्ट्रिंग, इंटीजर, बूलियन, और फ्लोट एक्स्ट्रा का समर्थन करता है।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | डिफ़ॉल्ट | विवरण |
|-----------|------|----------|---------|-------------|
| action | string | ✓ | — | इंटेंट एक्शन, जैसे `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | ब्रॉडकास्ट को सीमित करने के लिए लक्षित पैकेज |
| component | string | | — | स्पष्ट कंपोनेंट, जैसे `com.example.app/.MyReceiver` |
| extras | object | | — | की-वैल्यू एक्स्ट्रा (स्ट्रिंग, नंबर, बूलियन) |
| serial | string | | — | कई डिवाइस कनेक्टेड होने पर लक्षित डिवाइस सीरियल |

## उदाहरण

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
