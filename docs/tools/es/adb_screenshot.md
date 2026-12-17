# adb_screenshot

Captura una captura de pantalla del dispositivo Android conectado.

## Descripción

Captura la pantalla actual y la devuelve como un PNG codificado en base64. Opcionalmente recorta a una región específica de la pantalla.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| outputPath | string |  | Ruta local para guardar la captura de pantalla (opcional — usa un directorio temporal si no se proporciona) |
| quality | number |  | Calidad JPEG opcional (1-100). Si se especifica, el mimeType previsto es image/jpeg (por ahora se sigue devolviendo PNG) |
| region | object |  | Recortar a una región específica de la pantalla en píxeles |
| scale | number |  | Factor de escala opcional para aplicar a la captura de pantalla |
| serial | string |  | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Siempre devuelve un PNG codificado en base64 independientemente de `outputPath`.
- Use `region` para capturas de pantalla recortadas, p. ej. para capturar solo el área de un elemento de UI específico.

## Ejemplos

Pantalla completa:
```json
{}
```

Región recortada:
```json
{
  "region": { "x": 0, "y": 0, "width": 400, "height": 200 }
}
```
