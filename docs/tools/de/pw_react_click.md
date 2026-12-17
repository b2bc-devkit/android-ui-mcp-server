# pw_react_click

Eine React-Komponente klicken, indem der Fiber-Baum aufgelöst und der Handler direkt aus `memoizedProps` aufgerufen wird.

## Beschreibung

Im Gegensatz zu `pw_click` verwendet dieses Tool ausschließlich den React-Fiber-Pfad — es werden keine DOM-Events ausgelöst. Dies ist der empfohlene Ansatz für React 18+-Apps, bei denen das Auslösen synthetischer `MouseEvent`-Objekte nicht durch Reacts Event-Delegation auf dem Root-Container propagiert. Das Tool durchläuft den Fiber-Baum vom gefundenen DOM-Element aufwärts, um den nächsten Handler in `memoizedProps` zu finden und ruft diesen mit einem synthetischen Event-Objekt auf. Elemente können per CSS-Selektor (`selector`) oder per sichtbarem Textinhalt (`textContent`) gefunden werden.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | | — | CSS-Selektor zum Finden des Zielelements. Entweder `selector` oder `textContent` ist erforderlich |
| textContent | string | | — | Findet das spezifischste Element, dessen `textContent` diese Zeichenkette enthält. Bevorzugt für React-Komponenten ohne stabile CSS-Klassen |
| eventType | string | | click | Welcher React-Event-Handler aufgerufen wird: `click`, `contextmenu` oder `mousedown` |
| maxFiberDepth | number | | 15 | Wie viele Ebenen im React-Fiber-Baum nach dem Handler gesucht wird |
| payload | object | | — | Zusätzliche synthetische Event-Eigenschaften (z.B. `{ clientX: 100, clientY: 200 }`) |
| timeout | number | | 30000 | Timeout in Millisekunden für die Wartezeit auf Element-Sichtbarkeit bei Verwendung von `selector` |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Entweder `selector` oder `textContent` muss angegeben werden
- Es werden keine DOM-Events ausgelöst — der Handler wird direkt aufgerufen
- Bevorzugt für React 18+-Apps, bei denen synthetische Events nicht korrekt propagieren

## Beispiele

```json
{ "selector": "#submit-button" }
```

```json
{ "textContent": "Login", "eventType": "click" }
```

```json
{ "selector": ".menu-item", "eventType": "contextmenu", "maxFiberDepth": 20 }
```
