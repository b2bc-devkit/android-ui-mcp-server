# ui_find_by_image

Encuentra un elemento de UI coincidiendo una imagen de plantilla en la pantalla.

## Descripción

Toma una imagen de plantilla (ya sea desde una ruta de archivo o codificada en base64) y la busca en la pantalla actual del dispositivo usando coincidencia de plantillas. Devuelve las coordenadas de pantalla donde se encontró la plantilla.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| serial | string |  | Número de serie opcional del dispositivo |
| templateBase64 | string | ✓ | Imagen de plantilla codificada en base64 |
| threshold | number |  | Umbral de coincidencia (0–1). Mayor = coincidencia más estricta |
<!-- TOOL_PARAMETERS_END -->

## Notas

- La imagen de plantilla debe ser una porción recortada de la pantalla a la misma resolución que el dispositivo.
- Valores menores de `threshold` permiten coincidencias más permisivas pero pueden devolver falsos positivos.

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "templateBase64": "<base64-encoded-image>"
}
```
<!-- TOOL_EXAMPLES_END -->
