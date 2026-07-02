# ui_rotate

डिवाइस स्क्रीन को घुमाएँ।

## विवरण

स्क्रीन ओरिएंटेशन को पोर्ट्रेट, लैंडस्केप, या ऑटो-रोटेशन मोड पर सेट करता है।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| orientation | string | ✓ | `portrait`, `landscape`, `portrait_reverse`, `landscape_reverse`, या `auto` |
| serial | string | | वैकल्पिक डिवाइस सीरियल |

## उदाहरण

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
