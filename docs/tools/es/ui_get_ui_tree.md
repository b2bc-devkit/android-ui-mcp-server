# ui_get_ui_tree

Vuelca el árbol de accesibilidad de UI completo de la pantalla actual.

## Descripción

Devuelve la jerarquía XML sin procesar de UIAutomator2 de todos los elementos de UI visibles. Útil para entender la estructura completa de la pantalla, inspeccionar atributos de elementos y construir selectores XPath.

La salida puede ser grande para pantallas complejas. Use `ui_find_elements` o `ui_get_clickable_elements` para consultas específicas.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

```json
{}
```
