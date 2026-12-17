# ui_screenshot_element

Tomar una captura de pantalla de un elemento de UI específico.

## Descripción

Captura únicamente el área de la pantalla ocupada por el elemento de UI identificado por el selector XPath dado. Devuelve un PNG codificado en base64 de la región recortada del elemento.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selector XPath para identificar el elemento |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

```json
{ "selector": "//node[@resource-id='com.example:id/profileImage']" }
```

```json
{ "selector": "//node[@text='Submit']" }
```
