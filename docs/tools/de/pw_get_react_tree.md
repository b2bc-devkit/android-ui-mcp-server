# pw_get_react_tree

Den React-Komponentenbaum aus der verbundenen WebView abrufen.

## Beschreibung

Durchläuft den React-Fiber-Baum über die injizierte Playwright-Automatisierungs-Engine und gibt eine JSON-Repräsentation der Komponentenhierarchie zurück. Nützlich zum Inspizieren der React-Komponentenstruktur, Props und State in hybriden oder React-basierten Android-Apps.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| selector | string | ✓ | CSS-Selektor des zu untersuchenden Elements |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Erfordert, dass die App React in der WebView verwendet
- Große Bäume können länger zum Serialisieren dauern — `timeoutMs` entsprechend erhöhen
- Verwenden Sie `pw_select_react_component`, um dann mit einer bestimmten Komponente zu interagieren

## Beispiele

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
