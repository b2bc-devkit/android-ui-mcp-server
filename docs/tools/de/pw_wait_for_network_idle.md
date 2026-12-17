# pw_wait_for_network_idle

Warten, bis die WebView keine ausstehenden XHR- oder Fetch-Anfragen mehr hat.

## Beschreibung

Überwacht aktive Netzwerkanfragen aus der verbundenen WebView und wird aufgelöst, sobald für die angegebene Leerlaufzeit keine ausstehenden XHR- oder Fetch-Anfragen mehr vorhanden sind. Nützlich zum Warten nach Seitennavigation oder Aktionen, die Netzwerkaktivität auslösen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Optionale Seriennummer des Geräts |
| timeoutMs | number |  | `5000` | Maximale Wartezeit in Millisekunden |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Überwacht nur XHR und Fetch — verfolgt keine WebSockets oder andere Protokolle
- Verwenden Sie nach Navigation oder Schaltflächenklicks, die API-Aufrufe auslösen
- Erhöhen Sie `timeout` bei langsamen Netzwerkbedingungen

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
