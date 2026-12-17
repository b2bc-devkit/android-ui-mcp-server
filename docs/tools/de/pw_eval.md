# pw_eval

Einen JavaScript-Ausdruck im Kontext der verbundenen WebView auswerten.

## Beschreibung

Führt JavaScript innerhalb der WebView über die injizierte Playwright-Automatisierungs-Engine aus. Einzelne Ausdruckswerte werden unverändert übergeben. Code mit mehreren Anweisungen oder Code, der Variablendeklarationen (`var`/`let`/`const`) oder `return`-Anweisungen enthält, wird automatisch in eine IIFE (`(function(){...})()`) eingebettet, sofern der Ausdruck nicht bereits mit einer solchen beginnt.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | JavaScript-Ausdruck, der ausgewertet werden soll |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden. Erhöhen für Skripte, die Ergebnisse langsam liefern |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Rückgabewert wird zu JSON serialisiert
- Verwenden Sie `pw_inject_script` für komplexere Skripte, die `await` auf oberster Ebene benötigen
- IIFE-Auto-Wrapping behandelt die meisten Fälle mit mehreren Anweisungen automatisch

## Beispiele

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
