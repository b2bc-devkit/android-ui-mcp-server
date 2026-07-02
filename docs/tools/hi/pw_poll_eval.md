# pw_poll_eval

स्टॉप स्थिति पूरी होने या maxIterations तक पहुँचने तक pw_eval को बार-बार चलाएँ।

## विवरण

WebView में एक JavaScript एक्सप्रेशन का बार-बार मूल्यांकन करता है जब तक कि स्टॉप स्थिति पूरी नहीं हो जाती या `maxIterations` तक नहीं पहुँच जाता। स्टॉप स्थिति एक JavaScript बूलियन एक्सप्रेशन है जिसका मूल्यांकन वर्तमान पुनरावृत्ति के स्थानीय चर `result` के साथ किया जाता है। ऐसे अतुल्यकालिक स्थिति परिवर्तनों के लिए प्रतीक्षा करने के लिए उपयोगी है जिन्हें एकल eval द्वारा नहीं देखा जा सकता।

## पैरामीटर

| पैरामीटर | प्रकार | आवश्यक | डिफ़ॉल्ट | विवरण |
|-----------|------|----------|---------|-------------|
| expression | string | yes | — | प्रत्येक पुनरावृत्ति में निष्पादित JavaScript एक्सप्रेशन |
| stopCondition | string | yes | — | JavaScript बूलियन एक्सप्रेशन जिसका मूल्यांकन वर्तमान पुनरावृत्ति के स्थानीय चर `result` के साथ किया जाता है |
| maxIterations | number | yes | — | पोलिंग पुनरावृत्तियों की अधिकतम संख्या |
| intervalMs | number | yes | — | पुनरावृत्तियों के बीच मिलिसेकंड में विलंब |
| returnAll | boolean | | false | true होने पर, सभी पुनरावृत्ति परिणाम लौटाता है; अन्यथा केवल अंतिम परिणाम |
| timeoutMs | number | | 30000 | evaluate के लिए प्रति-पुनरावृत्ति RPC टाइमआउट |
| packageName | string | | — | स्पष्ट WebView चयन के लिए वैकल्पिक पैकेज नाम |

## टिप्पणियाँ

- एक सक्रिय WebView कनेक्शन की आवश्यकता है (पहले `ui_webview connect` या कोई भी `pw_*` टूल उपयोग करें)
- `stopCondition` एक्सप्रेशन को एक स्थानीय `result` चर तक पहुँच प्राप्त है जो वर्तमान पुनरावृत्ति के मान से बंधा है
- संपूर्ण पोलिंग इतिहास की जाँच करने के लिए `returnAll: true` का उपयोग करें

## उदाहरण

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 20,
  "intervalMs": 500
}
```

```json
{
  "expression": "window.__APP_STATE__.loading",
  "stopCondition": "result === false",
  "maxIterations": 50,
  "intervalMs": 200,
  "returnAll": true
}
```
