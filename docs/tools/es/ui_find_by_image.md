# ui_find_by_image

Encuentra un elemento de UI coincidiendo una imagen de plantilla en la pantalla.

## Descripción

Toma una imagen de plantilla (ya sea desde una ruta de archivo o codificada en base64) y la busca en la pantalla actual del dispositivo usando coincidencia de plantillas. Devuelve las coordenadas de pantalla donde se encontró la plantilla.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| templatePath | string | (o base64) | — | Ruta al archivo de imagen de plantilla |
| templateBase64 | string | (o path) | — | Imagen de plantilla codificada en base64 |
| threshold | number | | 0.8 | Umbral de coincidencia (0–1). Mayor = coincidencia más estricta |
| returnAll | boolean | | false | Devolver todas las coincidencias sobre el umbral. El predeterminado devuelve solo la mejor coincidencia. |
| serial | string | | — | Número de serie opcional del dispositivo |

## Notas

- La imagen de plantilla debe ser una porción recortada de la pantalla a la misma resolución que el dispositivo.
- Valores menores de `threshold` permiten coincidencias más permisivas pero pueden devolver falsos positivos.

## Ejemplos

```json
{
  "templatePath": "/path/to/button_template.png",
  "threshold": 0.9
}
```

```json
{
  "templateBase64": "<base64 string>",
  "returnAll": true,
  "threshold": 0.75
}
```
