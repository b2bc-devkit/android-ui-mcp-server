# ui_dismiss_dialog

Automatisch eine Schaltfläche in einem Dialog oder Berechtigungs-Popup finden und anklicken.

## Beschreibung

Durchsucht die UI-Hierarchie nach häufigen Dialog-/Popup-Schaltflächen-Beschriftungen und klickt die entsprechende. Dieses Tool behandelt System-Berechtigungsdialoge, Bestätigungsdialoge und benutzerdefinierte Alarm-Dialoge, ohne den genauen Schaltflächen-Text kennen zu müssen.

### Eingebaute Label-Sets

- **Akzeptieren** (Standard): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Ablehnen**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Benutzerdefinierte Labels werden vor den eingebauten Sets geprüft.

## Parameter

| Parameter | Typ | Erforderlich | Standardwert | Beschreibung |
|-----------|------|----------|---------|-------------|
| action | string | | `accept` | `accept` klickt Allow/OK/Grant/etc. `reject` klickt Deny/Cancel/etc. |
| customLabels | string[] | | — | Benutzerdefinierte Schaltflächen-Beschriftungen, nach denen gesucht wird (vor eingebauten Labels geprüft) |
| serial | string | | — | Optionale Seriennummer des Geräts |

## Beispiele

Einen Berechtigungsdialog akzeptieren:
```json
{}
```

Einen Dialog ablehnen/schließen:
```json
{ "action": "reject" }
```

Benutzerdefinierte Schaltflächen-Beschriftung:
```json
{ "customLabels": ["Got it", "Understood"] }
```
