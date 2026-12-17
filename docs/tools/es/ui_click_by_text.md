# ui_click_by_text

Hace clic en un elemento de UI nativo coincidiendo con su texto visible.

## Descripción

Busca en la jerarquía de UI actual un elemento cuyo texto o descripción de contenido coincida con la cadena dada, luego hace clic en él. Soporta coincidencia exacta y parcial de texto.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| text | string | ✓ | — | Texto a coincidir |
| exact | boolean | | true | Si es `true`, el texto debe coincidir exactamente. Si es `false`, se usa coincidencia parcial. |
| includeContentDescription | boolean | | true | Buscar también en `contentDescription` / etiqueta de accesibilidad |
| clickableOnly | boolean | | true | Solo coincidir con elementos marcados como clickeables |
| serial | string | | — | Número de serie opcional del dispositivo |

## Ejemplos

Coincidencia exacta:
```json
{ "text": "Sign In" }
```

Coincidencia parcial:
```json
{ "text": "Sign", "exact": false }
```
