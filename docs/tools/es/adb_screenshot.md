# adb_screenshot

Captura una captura de pantalla del dispositivo Android conectado.

## Descripción

Captura la pantalla actual y la devuelve como un PNG codificado en base64. Opcionalmente recorta a una región específica de la pantalla.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| outputPath | string | | Ruta local para guardar la captura de pantalla (opcional — usa un directorio temporal si no se proporciona) |
| region | object | | Recortar a una región específica de la pantalla en píxeles |
| region.x | number | (si region) | Borde izquierdo de la región en píxeles |
| region.y | number | (si region) | Borde superior de la región en píxeles |
| region.width | number | (si region) | Ancho de la región en píxeles |
| region.height | number | (si region) | Alto de la región en píxeles |
| serial | string | | Número de serie opcional del dispositivo cuando hay múltiples dispositivos conectados |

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
