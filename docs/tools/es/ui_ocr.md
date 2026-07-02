# ui_ocr

Extrae texto de la pantalla usando OCR (Reconocimiento Óptico de Caracteres).

## Descripción

Captura una captura de pantalla y ejecuta OCR para extraer el texto visible de la pantalla o de una región específica. Devuelve el texto junto con las coordenadas del cuadro delimitador para cada bloque de texto detectado.

Útil para leer texto renderizado en imágenes, fuentes personalizadas o vistas dibujadas dinámicamente donde el árbol de accesibilidad de UIAutomator no tiene atributos de texto.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| region | object | | Recortar a una región específica de la pantalla antes del OCR |
| region.x | number | | Borde izquierdo en píxeles |
| region.y | number | | Borde superior en píxeles |
| region.width | number | | Ancho en píxeles |
| region.height | number | | Alto en píxeles |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

OCR de pantalla completa:
```json
{}
```

OCR de región:
```json
{
  "region": { "x": 0, "y": 200, "width": 1080, "height": 300 }
}
```
