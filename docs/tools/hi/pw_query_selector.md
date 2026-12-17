# pw_query_selector

WebView में Playwright-शैली सेलेक्टर से मेल खाने वाला पहला DOM एलिमेंट खोजें।

## विवरण

सेलेक्टर से मेल खाने वाले पहले एलिमेंट का पता लगाने के लिए इंजेक्ट किए गए Playwright ऑटोमेशन इंजन का उपयोग करता है। एलिमेंट के गुण, एट्रिब्यूट्स, और बाउंडिंग बॉक्स लौटाता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-शैली सेलेक्टर (CSS, XPath, `text=`, `role=`, आदि) |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

```json
{ "selector": "h1" }
```

```json
{ "selector": "button[aria-label='Submit']" }
```
