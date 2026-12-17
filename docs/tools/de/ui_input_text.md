# ui_input_text

Text in das aktuell fokussierte oder ausgewählte Eingabefeld eingeben.

## Beschreibung

Sendet Texteingabe an das Gerät. Kann ein bestimmtes Element über einen Selektor anvisieren oder in das aktuell fokussierte Feld eingeben, wenn kein Selektor angegeben ist.

Unterstützt native Android-Eingabe und WebView-DOM-Eingabe. Im WebView-Modus wird das value-Attribut gesetzt und input/change-Ereignisse ausgelöst.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts |
| text | string | ✓ | Eingzugebender Text |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "text": "Hello"
}
```
<!-- TOOL_EXAMPLES_END -->
