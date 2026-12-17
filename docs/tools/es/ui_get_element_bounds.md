# ui_get_element_bounds

Obtiene el cuadro delimitador y las coordenadas centrales de un elemento de UI.

## Descripción

Busca en la jerarquía de UI un elemento que coincida con los criterios dados y devuelve sus límites de pantalla (`left`, `top`, `right`, `bottom`) y coordenadas centrales (`centerX`, `centerY`).

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| className | string | | Nombre de clase de Android, p. ej. `android.widget.Button` |
| text | string | | Coincidencia exacta de texto |
| resourceId | string | | Resource ID, p. ej. `com.example:id/submit` |
| contentDesc | string | | Descripción de contenido / etiqueta de accesibilidad |
| packageName | string | | Filtro por nombre de paquete |
| xpath | string | | XPath sin procesar, p. ej. `//node[@text="OK"]` |
| serial | string | | Número de serie opcional del dispositivo |

Se debe proporcionar al menos un criterio de filtro.

## Ejemplos

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
