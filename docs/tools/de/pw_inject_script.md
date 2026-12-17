# pw_inject_script

JavaScript in der verbundenen WebView über das Chrome DevTools Protocol injizieren und ausführen.

## Beschreibung

Führt beliebigen JavaScript-Code im WebView-Seitenkontext mit CDP's `Runtime.evaluate` aus. Unterstützt `await` für asynchrone Operationen. Im Gegensatz zu `pw_eval` wird das Skript direkt ohne IIFE-Wrapping ausgeführt, was volle Kontrolle über den Ausführungskontext bietet.

## Parameter

<!-- TOOL_PARAMETERS_START -->
| Parameter | Typ | Erforderlich | Beschreibung |
|-----------|------|----------|-------------|
| script | string | ✓ | JavaScript-Code, der ausgeführt werden soll. Kann `await` verwenden |
| serial | string |  | Optionale Seriennummer des Geräts |
<!-- TOOL_PARAMETERS_END -->

## Hinweise

- Das Skript läuft im Seitenkontext der WebView mit Zugriff auf `window`, `document`, etc.
- Unterstützt `await` auf oberster Ebene (CDP verarbeitet asynchrone Auswertung)
- Rückgabewert wird serialisiert und als Ergebnis zurückgegeben

## Beispiele

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
