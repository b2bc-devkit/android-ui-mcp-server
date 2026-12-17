# pw_inject_script

Chrome DevTools Protocol के माध्यम से कनेक्टेड WebView में JavaScript इंजेक्ट करें और निष्पादित करें।

## विवरण

CDP के `Runtime.evaluate` का उपयोग करके WebView पेज संदर्भ में कोई भी JavaScript कोड निष्पादित करता है। एसिंक ऑपरेशन के लिए `await` का समर्थन करता है। `pw_eval` के विपरीत, स्क्रिप्ट IIFE रैपिंग के बिना सीधे निष्पादित होती है, जो निष्पादन संदर्भ पर पूर्ण नियंत्रण देती है।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | डिफ़ॉल्ट | विवरण |
|-----------|------|----------|---------|-------------|
| script | string | ✓ | — | निष्पादित करने के लिए JavaScript कोड। `await` का उपयोग कर सकता है |
| packageName | string | | — | कई WebViews मौजूद होने पर स्पष्ट WebView चयन के लिए वैकल्पिक पैकेज नाम |

## टिप्पणियाँ

- स्क्रिप्ट WebView के पेज संदर्भ में चलती है जिसमें `window`, `document`, आदि तक पहुँच है
- टॉप लेवल पर `await` का समर्थन करता है (CDP एसिंक मूल्यांकन संभालता है)
- रिटर्न मान सीरियलाइज़ होकर परिणाम के रूप में लौटाया जाता है

## उदाहरण

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
