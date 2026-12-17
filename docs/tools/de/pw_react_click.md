# pw_react_click

Eine React-Komponente klicken, indem der Fiber-Baum aufgelöst und der Handler direkt aus `memoizedProps` aufgerufen wird.

## Beschreibung

Im Gegensatz zu `pw_click` verwendet dieses Tool ausschließlich den React-Fiber-Pfad — es werden keine DOM-Events ausgelöst. Dies ist der empfohlene Ansatz für React 18+-Apps, bei denen das Auslösen synthetischer `MouseEvent`-Objekte nicht durch Reacts Event-Delegation auf dem Root-Container propagiert. Das Tool durchläuft den Fiber-Baum vom gefundenen DOM-Element aufwärts, um den nächsten Handler in `memoizedProps` zu finden und ruft diesen mit einem synthetischen Event-Objekt auf. Elemente können per CSS-Selektor (`selector`) oder per sichtbarem Textinhalt (`textContent`) gefunden werden.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS-Selektor zum Finden des Zielelements. Entweder `selector` oder `textContent` ist erforderlich |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Entweder `selector` oder `textContent` muss angegeben werden
- Es werden keine DOM-Events ausgelöst — der Handler wird direkt aufgerufen
- Bevorzugt für React 18+-Apps, bei denen synthetische Events nicht korrekt propagieren

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
