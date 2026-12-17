# pw_wait_for_react_update

Auf das Auftreten eines React-Fiber-Updates in der verbundenen WebView warten.

## Beschreibung

Lauscht auf React-Fiber-Commit-Ereignisse über die injizierte Automatisierungs-Engine. Wird aufgelöst, wenn ein React-State/Props-Update-Zyklus abgeschlossen ist. Nützlich zum Synchronisieren der Automatisierung mit asynchronen React-State-Änderungen.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| timeout | number | | — | Maximale Zeit in Millisekunden zum Warten auf ein React-Fiber-Update (Playwright-Seite) |
| timeoutMs | number | | 30000 | CDP-RPC-Timeout in Millisekunden. Sollte größer als `timeout` sein |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- `timeoutMs` sollte immer größer als `timeout` sein, um ein CDP-Timeout vor dem Playwright-Timeout zu vermeiden
- Nützlich nach dem Auslösen von Aktionen, die asynchrone React-State-Änderungen verursachen (z. B. Schaltflächenklicks, API-Aufrufe)

## Beispiele

```json
{ "timeout": 5000, "timeoutMs": 10000 }
```
