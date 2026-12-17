# ui_wait_for_activity

Esperar hasta que una Activity específica de Android se convierta en la Activity en primer plano.

## Descripción

Consulta la Activity en primer plano a intervalos regulares hasta que coincida con el nombre de Activity esperado o se alcance el tiempo de espera. Útil para esperar después de un evento de navegación antes de interactuar con la nueva pantalla.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| activity | string | ✓ | — | Nombre de la Activity a esperar, p. ej. `com.example.app/.MainActivity` o solo `.MainActivity` |
| timeout | number | | 10000 | Tiempo máximo de espera en milisegundos |
| interval | number | | 500 | Intervalo de consulta en milisegundos |
| serial | string | | — | Número de serie opcional del dispositivo |

## Ejemplos

```json
{
  "activity": "com.example.app/.DashboardActivity",
  "timeout": 15000
}
```
