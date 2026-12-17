# pw_select_react_component

`react=` सेलेक्टर का उपयोग करके WebView में React कंपोनेंट चुनें।

## विवरण

Playwright `react=` सेलेक्टर सिंटैक्स का उपयोग करके कनेक्टेड WebView में React कंपोनेंट ढूँढता है और चुनता है। कंपोनेंट इंस्टेंस, उसके props, और DOM नोड के बारे में जानकारी लौटाता है। React-विशिष्ट एलिमेंट के साथ इंटरैक्ट करने से पहले पहले चरण के रूप में उपयोगी।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| selector | string | ✓ | Playwright-शैली सेलेक्टर |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## टिप्पणियाँ

- कंपोनेंट नाम केस-सेंसिटिव होते हैं
- Prop फ़िल्टर (`[prop=value]`) वैकल्पिक हैं
- कंपोनेंट नाम खोजने के लिए पहले `pw_get_react_tree` का उपयोग करें

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
