# ui_ocr

Extrae texto de la pantalla usando OCR (Reconocimiento Óptico de Caracteres).

## Descripción

Captura una captura de pantalla y ejecuta OCR para extraer el texto visible de la pantalla o de una región específica. Devuelve el texto junto con las coordenadas del cuadro delimitador para cada bloque de texto detectado.

Útil para leer texto renderizado en imágenes, fuentes personalizadas o vistas dibujadas dinámicamente donde el árbol de accesibilidad de UIAutomator no tiene atributos de texto.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| language | string |  | `eng` | Código de idioma OCR (por defecto: eng). Ejemplos: eng, pol, deu, fra, spa |
| region | object |  | — | Recortar a una región específica de la pantalla antes del OCR |
| returnWords | boolean |  | `false` | Incluir cuadros delimitadores a nivel de palabra en el resultado (por defecto: false) |
| serial | string |  | — | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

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
