# ui_wait_for_activity

किसी विशिष्ट Android Activity के फ़ोरग्राउंड एक्टिविटी बनने तक प्रतीक्षा करें।

## विवरण

नियमित अंतराल पर फ़ोरग्राउंड एक्टिविटी को जाँचता है जब तक कि वह अपेक्षित एक्टिविटी नाम से मैच न हो जाए या टाइमआउट न हो जाए। नेविगेशन इवेंट के बाद नई स्क्रीन के साथ इंटरैक्ट करने से पहले प्रतीक्षा करने के लिए उपयोगी है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| activity | string | ✓ | प्रतीक्षा के लिए एक्टिविटी नाम, जैसे `com.example.app/.MainActivity` या केवल `.MainActivity` |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
| timeoutMs | number |  | मिलीसेकंड में अधिकतम प्रतीक्षा समय |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
