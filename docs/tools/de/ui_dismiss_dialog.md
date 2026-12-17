# ui_dismiss_dialog

Automatisch eine Schaltfläche in einem Dialog oder Berechtigungs-Popup finden und anklicken.

## Beschreibung

Durchsucht die UI-Hierarchie nach häufigen Dialog-/Popup-Schaltflächen-Beschriftungen und klickt die entsprechende. Dieses Tool behandelt System-Berechtigungsdialoge, Bestätigungsdialoge und benutzerdefinierte Alarm-Dialoge, ohne den genauen Schaltflächen-Text kennen zu müssen.

### Eingebaute Label-Sets

- **Akzeptieren** (Standard): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Ablehnen**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Benutzerdefinierte Labels werden vor den eingebauten Sets geprüft.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| buttonText | string |  | Text der anzuklickenden Dialogschaltfläche (Standard "OK") |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
