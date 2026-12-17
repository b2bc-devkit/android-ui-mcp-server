# pw_scroll_into_view

Desplaza un elemento hacia el viewport visible usando element.scrollIntoView().

## Descripción

Desplaza el elemento coincidente al centro del viewport con comportamiento suave. Útil para traer elementos fuera de pantalla a la vista antes de interactuar con ellos. Utiliza el motor de automatización de Playwright inyectado en el WebView.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector CSS/Playwright del elemento a desplazar a la vista |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requiere una conexión activa de WebView (use `ui_webview connect` o cualquier herramienta `pw_*` primero)
- Desplaza el elemento al centro del viewport con comportamiento suave
- Útil antes de hacer clic o inspeccionar elementos fuera de pantalla

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
