# pw_poll_eval

`pw_eval` wiederholt ausführen, bis eine Stoppbedingung erfüllt ist oder die maximale Iterationsanzahl erreicht wird.

## Beschreibung

Führt einen JavaScript-Ausdruck in der WebView wiederholt aus und wertet nach jeder Iteration eine Stoppbedingung aus. Die Stoppbedingung ist ein boolescher JavaScript-Ausdruck, der mit der lokalen Variable `result` (dem Ergebnis der aktuellen Iteration) ausgewertet wird. Wenn die Stoppbedingung `true` ergibt, wird die Ausführung beendet. Optional können alle Iterationsergebnisse oder nur das letzte zurückgegeben werden.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | JavaScript-Ausdruck, der in jeder Iteration ausgeführt wird |
| intervalMs | number |  | `500` | Verzögerung zwischen Iterationen in Millisekunden |
| serial | string |  | — | Optionale Seriennummer des Geräts |
| timeoutMs | number |  | `5000` | RPC-Timeout pro Iteration für evaluate in Millisekunden |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Die Stoppbedingung wird mit der lokalen Variable `result` ausgewertet
- Ausdrücke mit mehreren Anweisungen werden automatisch in eine IIFE gewrapped

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "expression": "document.readyState"
}
```
<!-- TOOL_EXAMPLES_END -->
