# pw_wait_for_react_update

Auf das Auftreten eines React-Fiber-Updates in der verbundenen WebView warten.

## Beschreibung

Lauscht auf React-Fiber-Commit-Ereignisse über die injizierte Automatisierungs-Engine. Wird aufgelöst, wenn ein React-State/Props-Update-Zyklus abgeschlossen ist. Nützlich zum Synchronisieren der Automatisierung mit asynchronen React-State-Änderungen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Ziel-Selektor, von dem der Text beobachtet wird |
| serial | string |  | — | Optionale Seriennummer des Geräts |
| timeoutMs | number |  | `5000` | CDP-RPC-Timeout in Millisekunden. Sollte größer als `timeout` sein |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- `timeoutMs` sollte immer größer als `timeout` sein, um ein CDP-Timeout vor dem Playwright-Timeout zu vermeiden
- Nützlich nach dem Auslösen von Aktionen, die asynchrone React-State-Änderungen verursachen (z. B. Schaltflächenklicks, API-Aufrufe)

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
