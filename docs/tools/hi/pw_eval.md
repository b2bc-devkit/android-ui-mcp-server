# pw_eval

कनेक्टेड WebView संदर्भ में JavaScript एक्सप्रेशन का मूल्यांकन करें।

## विवरण

इंजेक्ट किए गए Playwright ऑटोमेशन इंजन के माध्यम से WebView के अंदर JavaScript निष्पादित करता है। सिंगल-एक्सप्रेशन मान जैसे हैं वैसे ही पास किए जाते हैं। मल्टी-स्टेटमेंट कोड या वेरिएबल डिक्लरेशन (`var`/`let`/`const`) या `return` स्टेटमेंट वाले कोड को स्वचालित रूप से IIFE (`(function(){...})()`) में लपेटा जाता है, जब तक कि एक्सप्रेशन पहले से इससे शुरू न हो।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| expression | string | ✓ | मूल्यांकन के लिए JavaScript एक्सप्रेशन |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## टिप्पणियाँ

- रिटर्न मान JSON में सीरियलाइज़ किया जाता है
- अधिक जटिल स्क्रिप्ट के लिए `pw_inject_script` का उपयोग करें जिन्हें टॉप लेवल पर `await` की आवश्यकता है
- IIFE ऑटो-रैपिंग अधिकांश मल्टी-स्टेटमेंट मामलों को स्वचालित रूप से संभालती है

## उदाहरण

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
