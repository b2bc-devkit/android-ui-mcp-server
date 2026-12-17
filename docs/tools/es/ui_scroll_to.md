# ui_scroll_to

Desplazar la pantalla o un contenedor desplazable para traer un elemento a la vista.

## Descripción

Se desplaza en la dirección especificada hasta que el elemento objetivo es visible, o se desplaza a un elemento específico identificado por un selector. Admite contenedores desplazables de UI nativa.

## Parámetros

| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| selector | string | | Selector XPath del elemento objetivo al que desplazarse |
| direction | string | | Dirección de desplazamiento: `up`, `down`, `left`, `right` |
| scrollSteps | number | | Número de pasos de desplazamiento (predeterminado: 5) |
| containerSelector | string | | XPath del contenedor desplazable (predeterminado: primera vista desplazable) |
| serial | string | | Número de serie opcional del dispositivo |

## Ejemplos

Desplazar hacia abajo hasta que el elemento sea visible:
```json
{ "selector": "//node[@text='Footer']", "direction": "down" }
```

Desplazar a la izquierda en una lista horizontal:
```json
{ "direction": "left", "scrollSteps": 3 }
```
