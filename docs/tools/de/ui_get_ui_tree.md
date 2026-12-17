# ui_get_ui_tree

Den vollständigen UI-Accessibility-Baum des aktuellen Bildschirms dumpen.

## Beschreibung

Gibt die rohe UIAutomator2-XML-Hierarchie aller sichtbaren UI-Elemente zurück. Nützlich zum Verstehen der vollständigen Bildschirmstruktur, zum Inspizieren von Elementattributen und zum Erstellen von XPath-Selektoren.

Die Ausgabe kann bei komplexen Bildschirmen groß sein. Verwenden Sie `ui_find_elements` oder `ui_get_clickable_elements` für gezielte Abfragen.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| serial | string |  | Optionale Seriennummer des Geräts, wenn mehrere Geräte verbunden sind |
<!-- TOOL_PARAMETERS_END -->

## Beispiele

```json
{}
```
