# pw_wait_for_selector

Auf das Erscheinen eines Elements warten, das einem Playwright-artigen Selektor in der WebView entspricht.

## Beschreibung

Verwendet die injizierte Playwright-Automatisierungs-Engine, um abzufragen, bis das angegebene Element den gewünschten Zustand erreicht (`attached` oder `visible`). Löst einen Fehler aus, wenn das Timeout erreicht wird.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-artiger Selektor |
| timeout | number | | Browser-Standard | Playwright-Operation-Timeout in Millisekunden |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden. Erhöhen, wenn WebView oder Seite langsam reagiert |
| state | string | | — | `attached` oder `visible`. Standard ist Playwrights Standardwert (`visible`) |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- `attached` — Element existiert im DOM (kann versteckt sein)
- `visible` — Element ist im Viewport sichtbar

## Beispiele

```json
{ "selector": ".spinner", "state": "attached", "timeout": 5000 }
```

```json
{ "selector": "#content", "state": "visible" }
```
