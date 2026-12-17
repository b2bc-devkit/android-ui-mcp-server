# ui_rotate

डिवाइस स्क्रीन को घुमाएँ।

## विवरण

स्क्रीन ओरिएंटेशन को पोर्ट्रेट, लैंडस्केप, या ऑटो-रोटेशन मोड पर सेट करता है।

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| direction | string | ✓ | लक्ष्य रोटेशन दिशा. अनुमत मान: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
