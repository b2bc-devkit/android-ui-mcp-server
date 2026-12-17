# pw_wait_for_selector

WebView में Playwright-शैली सेलेक्टर से मेल खाने वाले एलिमेंट के प्रकट होने की प्रतीक्षा करें।

## विवरण

निर्दिष्ट एलिमेंट वांछित स्थिति (`attached` या `visible`) में आने तक पोल करने के लिए इंजेक्ट किए गए Playwright ऑटोमेशन इंजन का उपयोग करता है। टाइमआउट होने पर थ्रो करता है।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | डिफ़ॉल्ट | विवरण |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-शैली सेलेक्टर |
| timeout | number | | ब्राउज़र डिफ़ॉल्ट | मिलीसेकंड में Playwright ऑपरेशन टाइमआउट |
| timeoutMs | number | | 30000 | मिलीसेकंड में CDP RPC टाइमआउट। WebView या पेज के धीरे प्रतिक्रिया देने पर बढ़ाएँ |
| state | string | | — | `attached` या `visible`। Playwright के डिफ़ॉल्ट (`visible`) पर डिफ़ॉल्ट |
| packageName | string | | — | स्पष्ट WebView चयन के लिए वैकल्पिक पैकेज नाम |

## टिप्पणियाँ

- `attached` — एलिमेंट DOM में मौजूद है (छिपा हो सकता है)
- `visible` — एलिमेंट व्यूपोर्ट में दृश्यमान है

## उदाहरण

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
