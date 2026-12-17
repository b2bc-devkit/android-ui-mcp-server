# ui_get_clickable_elements

Obtiene todos los elementos interactivos (clickeables/enfocables) de la jerarquía de UI actual.

## Descripción

Vuelca la jerarquía de UI actual y devuelve solo los elementos que son clickeables o enfocables, con sus etiquetas de texto, resource IDs, descripciones de contenido y coordenadas centrales de toque.

Úselo cuando necesite encontrar rápidamente todos los elementos interactivos sin analizar el árbol de UI completo.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| includeFocusable | boolean | | true | Incluir también elementos enfocables que no son explícitamente clickeables |
| packageName | string | | — | Filtrar por nombre de paquete — solo devolver elementos de este paquete |
| serial | string | | — | Número de serie del dispositivo (opcional, usa el primer dispositivo si se omite) |

## Ejemplos

```json
{}
```

```json
{ "packageName": "com.example.app", "includeFocusable": false }
```
