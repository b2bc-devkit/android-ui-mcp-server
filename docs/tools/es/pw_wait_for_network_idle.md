# pw_wait_for_network_idle

Espera hasta que el WebView no tenga solicitudes XHR o fetch pendientes.

## Descripción

Monitorea las solicitudes de red activas del WebView conectado y se resuelve una vez que no hay solicitudes XHR o fetch pendientes durante el tiempo de inactividad especificado. Útil para esperar después de la navegación de página o acciones que disparan actividad de red.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Número de serie opcional del dispositivo |
| timeoutMs | number |  | `5000` | Tiempo máximo de espera en milisegundos |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Solo monitorea XHR y fetch — no rastrea WebSockets ni otros protocolos
- Use después de navegación o pulsaciones de botones que disparan llamadas API
- Aumente `timeout` para condiciones de red lentas

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
