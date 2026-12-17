# pw_scroll_into_view

Desplaza un elemento hacia el viewport visible usando element.scrollIntoView().

## Descripción

Desplaza el elemento coincidente al centro del viewport con comportamiento suave. Útil para traer elementos fuera de pantalla a la vista antes de interactuar con ellos. Utiliza el motor de automatización de Playwright inyectado en el WebView.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| selector | string | sí | — | Selector CSS/Playwright del elemento a desplazar a la vista |
| timeoutMs | number | | 30000 | Tiempo de espera RPC CDP en milisegundos |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Desplaza el elemento al centro del viewport con comportamiento suave
- Útil antes de hacer clic o inspeccionar elementos fuera de pantalla

## Ejemplos

```json
{ "selector": "#submit-button" }
```

```json
{ "selector": ".list-item:nth-child(42)", "timeoutMs": 10000 }
```
