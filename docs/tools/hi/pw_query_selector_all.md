# pw_query_selector_all

WebView में Playwright-शैली सेलेक्टर से मेल खाने वाले सभी DOM एलिमेंट खोजें।

## विवरण

सेलेक्टर से मेल खाने वाले सभी एलिमेंट का पता लगाने के लिए इंजेक्ट किए गए Playwright ऑटोमेशन इंजन का उपयोग करता है। एलिमेंट की सूची उनके गुण, एट्रिब्यूट्स, और बाउंडिंग बॉक्स के साथ लौटाता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-शैली सेलेक्टर (CSS, XPath, `text=`, `role=`, आदि) |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

```json
{ "selector": "li.item" }
```

```json
{ "selector": "input[type='checkbox']" }
```
