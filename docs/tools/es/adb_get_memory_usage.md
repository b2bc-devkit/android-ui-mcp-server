# adb_get_memory_usage

Obtiene estadísticas de uso de memoria de una aplicación Android.

## Descripción

Devuelve el desglose de PSS (Proportional Set Size) incluyendo heap nativo, heap Dalvik, gráficos, pila y memoria total. Todos los valores están en kilobytes.

Usa `adb shell dumpsys meminfo <packageName>` internamente.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| package | string | ✓ | Nombre del paquete de la aplicación, p. ej. `com.example.myapp` |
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
