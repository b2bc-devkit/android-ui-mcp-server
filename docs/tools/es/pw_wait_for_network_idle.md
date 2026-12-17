# pw_wait_for_network_idle

Espera hasta que el WebView no tenga solicitudes XHR o fetch pendientes.

## Descripción

Monitorea las solicitudes de red activas del WebView conectado y se resuelve una vez que no hay solicitudes XHR o fetch pendientes durante el tiempo de inactividad especificado. Útil para esperar después de la navegación de página o acciones que disparan actividad de red.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| timeout | number | | 10000 | Tiempo máximo de espera en milisegundos |
| idleTime | number | | 500 | Duración mínima sin solicitudes pendientes para considerar la red inactiva (ms) |
| packageName | string | | — | Nombre de paquete opcional para selección explícita de WebView |

## Notas

- Solo monitorea XHR y fetch — no rastrea WebSockets ni otros protocolos
- Use después de navegación o pulsaciones de botones que disparan llamadas API
- Aumente `timeout` para condiciones de red lentas

## Ejemplos

```json
{}
```

```json
{ "timeout": 15000, "idleTime": 1000 }
```
