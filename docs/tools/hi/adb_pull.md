# adb_pull

कनेक्टेड Android डिवाइस से लोकल मशीन पर फ़ाइल खींचें।

## विवरण

`adb pull` का उपयोग करके डिवाइस के फ़ाइल सिस्टम से एक फ़ाइल को लोकल पाथ पर स्थानांतरित करता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| localPath | string | ✓ | लोकल पाथ जहाँ फ़ाइल सहेजी जानी चाहिए |
| remotePath | string | ✓ | डिवाइस पर पाथ, जैसे `/sdcard/DCIM/photo.jpg` |
| serial | string |  | कई डिवाइस कनेक्टेड होने पर वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
