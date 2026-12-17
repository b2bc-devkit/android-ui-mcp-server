# pw_wait_for_network_idle

Warten, bis die WebView keine ausstehenden XHR- oder Fetch-Anfragen mehr hat.

## Beschreibung

Überwacht aktive Netzwerkanfragen aus der verbundenen WebView und wird aufgelöst, sobald für die angegebene Leerlaufzeit keine ausstehenden XHR- oder Fetch-Anfragen mehr vorhanden sind. Nützlich zum Warten nach Seitennavigation oder Aktionen, die Netzwerkaktivität auslösen.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| timeout | number | | 10000 | Maximale Wartezeit in Millisekunden |
| idleTime | number | | 500 | Mindestdauer ohne ausstehende Anfragen, um das Netzwerk als leerlaufend zu betrachten (ms) |
| packageName | string | | — | Optionaler Paketname zur expliziten WebView-Auswahl |

## Hinweise

- Überwacht nur XHR und Fetch — verfolgt keine WebSockets oder andere Protokolle
- Verwenden Sie nach Navigation oder Schaltflächenklicks, die API-Aufrufe auslösen
- Erhöhen Sie `timeout` bei langsamen Netzwerkbedingungen

## Beispiele

```json
{}
```

```json
{ "timeout": 15000, "idleTime": 1000 }
```
