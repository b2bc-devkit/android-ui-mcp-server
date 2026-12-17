# ui_launch_app

Lanza una aplicación en el dispositivo Android por nombre de paquete.

## Descripción

Inicia la aplicación dada usando el gestor de paquetes para encontrar y lanzar su actividad principal de launcher. Equivalente a tocar el icono de la aplicación en la pantalla de inicio.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| package | string | ✓ | Nombre del paquete de la aplicación a lanzar, p. ej. `com.example.myapp` |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
