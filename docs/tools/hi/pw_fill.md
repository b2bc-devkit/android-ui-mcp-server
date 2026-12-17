# pw_fill

Playwright-शैली सेलेक्टर का उपयोग करके इनपुट एलिमेंट को एक मान से भरें।

## विवरण

कनेक्टेड WebView में इंजेक्ट किए गए Playwright ऑटोमेशन इंजन के माध्यम से इनपुट/textarea एलिमेंट का पता लगाता है, उसे साफ़ करता है, और निर्दिष्ट मान टाइप करता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| selector | string | ✓ | इनपुट एलिमेंट को टारगेट करने वाला Playwright-शैली सेलेक्टर |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
| value | string | ✓ | इनपुट में भरने के लिए मान |
<!-- TOOL_PARAMETERS_END -->

## टिप्पणियाँ

- भरने से पहले मौजूदा मान साफ़ करता है
- फॉर्म जमा करने के लिए भरने के बाद `Enter` के साथ `pw_press` का उपयोग करें

## उदाहरण

```json
{ "selector": "input[name='email']", "value": "user@example.com" }
```

```json
{ "selector": "#search-box", "value": "android automation" }
```
