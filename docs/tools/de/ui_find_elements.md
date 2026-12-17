# ui_find_elements

Alle UI-Elemente finden, die bestimmten Kriterien in der aktuellen Ansichtshierarchie entsprechen.

## Beschreibung

Durchsucht die UIAutomator2-UI-Hierarchie (oder das WebView-DOM) nach Elementen, die einem oder mehreren Kriterien entsprechen. Unterstützt XPath, Klassenname, Text, Resource ID, Content-Beschreibung, Paketname und Klickbarkeits-Filter.

Wenn `webview: true`, wird das verbundene WebView-DOM mit einem CSS-Selektor abgefragt.

## Parameter

| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| xpath | string | | Rohe XPath-Ausdruck. Elemente sind `<node>`-Tags: `//node[@class="..."]` |
| className | string | | Android-Klassenname, z. B. `android.widget.Button` |
| text | string | | Exakte Textübereinstimmung |
| textContains | string | | Teilweise Textübereinstimmung (Teilstring) |
| resourceId | string | | Resource ID, z. B. `com.example:id/submit` |
| contentDesc | string | | Content-Beschreibung / Accessibility-Label |
| packageName | string | | Paketname-Filter, z. B. `com.example.app` |
| clickable | boolean | | Nur klickbare Elemente zurückgeben |
| maxResults | number | | Maximale Anzahl zurückzugebender Elemente (Standard: 50) |
| webview | boolean | | Statt in nativer UI im verbundenen WebView-DOM suchen |
| cssSelector | string | | CSS-Selektor für den WebView-Modus (verwendet, wenn `webview: true`) |
| serial | string | | Optionale Seriennummer des Geräts (nur nativer UI-Modus) |

## Beispiele

Alle Schaltflächen finden:
```json
{ "className": "android.widget.Button" }
```

Nach Text finden:
```json
{ "text": "Login" }
```

In WebView per CSS finden:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
