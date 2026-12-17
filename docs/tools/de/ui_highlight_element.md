# ui_highlight_element

Ein UI-Element auf dem Gerätebildschirm visuell hervorheben.

## Beschreibung

Zeichnet ein farbiges Overlay oder einen Rahmen auf ein UI-Element, das durch XPath identifiziert wird. Nützlich für Screenshot-Fehlersuche — machen Sie nach dem Hervorheben einen Screenshot, um visuell zu bestätigen, welches Element anvisiert wurde.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | XPath-Selektor, der das hervorzuhebende Element identifiziert |
| serial | string | | Optionale Seriennummer des Geräts |

## Beispiele

```json
{ "selector": "//node[@text='Login']" }
```
