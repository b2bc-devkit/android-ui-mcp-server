# adb_push

लोकल मशीन से कनेक्टेड Android डिवाइस पर फ़ाइल पुश करें।

## विवरण

`adb push` का उपयोग करके एक लोकल फ़ाइल को डिवाइस के फ़ाइल सिस्टम पर स्थानांतरित करता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| localPath | string | ✓ | पुश करने के लिए फ़ाइल का लोकल पाथ |
| remotePath | string | ✓ | डिवाइस पर रिमोट पाथ जहाँ फ़ाइल सहेजी जानी चाहिए |
| serial | string |  | कई डिवाइस कनेक्टेड होने पर वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
