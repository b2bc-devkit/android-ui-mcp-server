# adb_pull

कनेक्टेड Android डिवाइस से लोकल मशीन पर फ़ाइल खींचें।

## विवरण

`adb pull` का उपयोग करके डिवाइस के फ़ाइल सिस्टम से एक फ़ाइल को लोकल पाथ पर स्थानांतरित करता है।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| remotePath | string | ✓ | डिवाइस पर पाथ, जैसे `/sdcard/DCIM/photo.jpg` |
| localPath | string | ✓ | लोकल पाथ जहाँ फ़ाइल सहेजी जानी चाहिए |
| serial | string | | कई डिवाइस कनेक्टेड होने पर वैकल्पिक डिवाइस सीरियल |

## उदाहरण

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
