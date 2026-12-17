# pw_wait_for_selector

Auf das Erscheinen eines Elements warten, das einem Playwright-artigen Selektor in der WebView entspricht.

## Beschreibung

Verwendet die injizierte Playwright-Automatisierungs-Engine, um abzufragen, bis das angegebene Element den gewünschten Zustand erreicht (`attached` oder `visible`). Löst einen Fehler aus, wenn das Timeout erreicht wird.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright-artiger Selektor |
| serial | string |  | — | Optionale Seriennummer des Geräts |
| timeoutMs | number |  | `5000` | CDP-RPC-Timeout in Millisekunden. Erhöhen, wenn WebView oder Seite langsam reagiert |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- `attached` — Element existiert im DOM (kann versteckt sein)
- `visible` — Element ist im Viewport sichtbar

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
