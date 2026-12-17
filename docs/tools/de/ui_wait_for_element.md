# ui_wait_for_element

Warten, bis ein UI-Element auf dem Bildschirm erscheint.

## Beschreibung

Fragt ab, bis das angegebene Element sichtbar wird oder das Timeout erreicht ist. Funktioniert sowohl im nativen UIAutomator-Modus als auch im WebView-DOM-Modus. Nützlich, um nach Navigation, Inhaltsladen oder asynchronen Zustandsänderungen zu warten.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| timeoutMs | number |  | Maximale Wartezeit in Millisekunden |
| xpath | string | ✓ | Nativ: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:` oder Klartext. CSS-Selektor, wenn `webview: true` |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Im WebView-Modus muss zunächst `ui_webview connect` aufgerufen werden
- Gibt bei Erfolg Elementinformationen (Begrenzungen, Attribute) zurück
- Gibt einen Fehler zurück, wenn das Timeout erreicht wird, ohne das Element zu finden

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
