# pw_poll_eval

`pw_eval` wiederholt ausführen, bis eine Stoppbedingung erfüllt ist oder die maximale Iterationsanzahl erreicht wird.

## Beschreibung

Führt einen JavaScript-Ausdruck in der WebView wiederholt aus und wertet nach jeder Iteration eine Stoppbedingung aus. Die Stoppbedingung ist ein boolescher JavaScript-Ausdruck, der mit der lokalen Variable `result` (dem Ergebnis der aktuellen Iteration) ausgewertet wird. Wenn die Stoppbedingung `true` ergibt, wird die Ausführung beendet. Optional können alle Iterationsergebnisse oder nur das letzte zurückgegeben werden.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | JavaScript-Ausdruck, der in jeder Iteration ausgeführt wird |
| stopCondition | string | ✓ | — | Boolescher JavaScript-Ausdruck, ausgewertet mit der lokalen Variable `result` aus der aktuellen Iteration |
| maxIterations | number | ✓ | — | Maximale Anzahl von Polling-Iterationen |
| intervalMs | number | ✓ | — | Verzögerung zwischen Iterationen in Millisekunden |
| returnAll | boolean | | false | Wenn `true`, werden alle Iterationsergebnisse zurückgegeben; sonst nur das letzte |
| timeoutMs | number | | 30000 | RPC-Timeout pro Iteration für evaluate in Millisekunden |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Erfordert eine aktive WebView-Verbindung (verwenden Sie zuerst `ui_webview connect` oder ein beliebiges `pw_*`-Tool)
- Die Stoppbedingung wird mit der lokalen Variable `result` ausgewertet
- Ausdrücke mit mehreren Anweisungen werden automatisch in eine IIFE gewrapped

## Beispiele

```json
{
  "expression": "document.querySelector('.status')?.textContent",
  "stopCondition": "result && result.includes('Ready')",
  "maxIterations": 10,
  "intervalMs": 2000
}
```

```json
{
  "expression": "document.title",
  "stopCondition": "result === 'Dashboard'",
  "maxIterations": 5,
  "intervalMs": 1000,
  "returnAll": true
}
```
