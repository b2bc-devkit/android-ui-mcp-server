# ui_press_key

Android डिवाइस पर की इवेंट भेजें।

## विवरण

`adb shell input keyevent` के माध्यम से एक `KEYCODE_*` इवेंट भेजता है। नामित की (जैसे, `home`, `back`, `enter`, `volume_up`) और सीधे संख्यात्मक की कोड का समर्थन करता है।

### सामान्य की नाम

| की | विवरण |
|-----|-------------|
| `home` | Home बटन (KEYCODE_HOME) |
| `back` | Back बटन (KEYCODE_BACK) |
| `enter` | Enter की |
| `space` | स्पेस बार |
| `delete` / `backspace` | डिलीट/बैकस्पेस |
| `volume_up` / `volume_down` | वॉल्यूम की |
| `power` | पावर बटन |
| `dpad_up/down/left/right` | D-pad नेविगेशन |
| `copy` / `paste` / `cut` | क्लिपबोर्ड शॉर्टकट |
| `screenshot` | स्क्रीनशॉट की |
| `app_switch` | हाल के ऐप्स की |
| `escape` | एस्केप की |

## पैरामीटर

<!-- TOOL_PARAMETERS_START -->
| पैरामीटर | प्रकार | आवश्यक | विवरण |
|-----------|------|----------|-------------|
| keycode | string | ✓ | की नाम (तालिका देखें) या संख्यात्मक Android की कोड |
| serial | string |  | वैकल्पिक डिवाइस सीरियल |
<!-- TOOL_PARAMETERS_END -->

## उदाहरण

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
