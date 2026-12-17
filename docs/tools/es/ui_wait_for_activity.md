# ui_wait_for_activity

Esperar hasta que una Activity específica de Android se convierta en la Activity en primer plano.

## Descripción

Consulta la Activity en primer plano a intervalos regulares hasta que coincida con el nombre de Activity esperado o se alcance el tiempo de espera. Útil para esperar después de un evento de navegación antes de interactuar con la nueva pantalla.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| activity | string | ✓ | Nombre de la Activity a esperar, p. ej. `com.example.app/.MainActivity` o solo `.MainActivity` |
| serial | string |  | Número de serie opcional del dispositivo |
| timeoutMs | number |  | Tiempo máximo de espera en milisegundos |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
