# ui_find_elements

Encuentra todos los elementos de UI que coinciden con criterios dados en la jerarquía de vista actual.

## Descripción

Busca en la jerarquía de UI de UIAutomator2 (o DOM de WebView) elementos que coincidan con uno o más criterios. Soporta filtros por XPath, nombre de clase, texto, resource ID, descripción de contenido, nombre de paquete y clickeabilidad.

Cuando `webview: true`, consulta el DOM del WebView conectado usando un selector CSS.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| xpath | string | | Expresión XPath sin procesar. Los elementos son etiquetas `<node>`: `//node[@class="..."]` |
| className | string | | Nombre de clase de Android, p. ej. `android.widget.Button` |
| text | string | | Coincidencia exacta de texto |
| textContains | string | | Coincidencia parcial de texto (subcadena) |
| resourceId | string | | Resource ID, p. ej. `com.example:id/submit` |
| contentDesc | string | | Descripción de contenido / etiqueta de accesibilidad |
| packageName | string | | Filtro por nombre de paquete, p. ej. `com.example.app` |
| clickable | boolean | | Solo devolver elementos clickeables |
| maxResults | number | | Máximo de elementos a devolver (predeterminado: 50) |
| webview | boolean | | Buscar en el DOM del WebView conectado en lugar de la UI nativa |
| cssSelector | string | | Selector CSS para modo WebView (usado cuando `webview: true`) |
| serial | string | | Número de serie opcional del dispositivo (solo modo UI nativa) |

## Ejemplos

Encuentra todos los botones:
```json
{ "className": "android.widget.Button" }
```

Buscar por texto:
```json
{ "text": "Login" }
```

Buscar en WebView por CSS:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
