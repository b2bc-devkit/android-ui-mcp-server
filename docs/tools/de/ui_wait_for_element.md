# ui_wait_for_element

Warten, bis ein UI-Element auf dem Bildschirm erscheint.

## Beschreibung

Fragt ab, bis das angegebene Element sichtbar wird oder das Timeout erreicht ist. Funktioniert sowohl im nativen UIAutomator-Modus als auch im WebView-DOM-Modus. Nützlich, um nach Navigation, Inhaltsladen oder asynchronen Zustandsänderungen zu warten.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Nativ: XPath (`//...`), `@id:`, `@desc:`, `@class:`, `@text:` oder Klartext. CSS-Selektor, wenn `webview: true` |
| timeoutMs | number | | 10000 | Maximale Wartezeit in Millisekunden |
| webview | boolean | | false | Wenn `true`, auf einen CSS-Selektor im verbundenen WebView-DOM warten |
| serial | string | | — | Optionale Seriennummer des Geräts |

## Hinweise

- Im WebView-Modus muss zunächst `ui_webview connect` aufgerufen werden
- Gibt bei Erfolg Elementinformationen (Begrenzungen, Attribute) zurück
- Gibt einen Fehler zurück, wenn das Timeout erreicht wird, ohne das Element zu finden

## Beispiele

```json
{ "selector": "@id:loadingSpinner", "timeoutMs": 15000 }
```

```json
{ "selector": ".dashboard-content", "webview": true, "timeoutMs": 10000 }
```
