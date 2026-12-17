# ui_dismiss_dialog

Encuentra y hace clic automáticamente en un botón de un diálogo o ventana emergente de permisos.

## Descripción

Escanea la jerarquía de UI en busca de etiquetas comunes de botones de diálogo/ventana emergente y hace clic en el apropiado. Esta herramienta maneja diálogos de permisos del sistema, diálogos de confirmación y diálogos de alerta personalizados sin necesidad de conocer el texto exacto del botón.

### Conjuntos de Etiquetas Integrados

- **Aceptar** (predeterminado): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Rechazar**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Las etiquetas personalizadas se verifican antes que los conjuntos integrados.

## Parámetros

| Parámetro | Tipo | Requerido | Predeterminado | Descripción |
|-----------|------|----------|---------|-------------|
| action | string | | `accept` | `accept` hace clic en Allow/OK/Grant/etc. `reject` hace clic en Deny/Cancel/etc. |
| customLabels | string[] | | — | Etiquetas de botón personalizadas a buscar (verificadas antes que las etiquetas integradas) |
| serial | string | | — | Número de serie opcional del dispositivo |

## Ejemplos

Aceptar un diálogo de permisos:
```json
{}
```

Descartar/cancelar un diálogo:
```json
{ "action": "reject" }
```

Etiqueta de botón personalizada:
```json
{ "customLabels": ["Got it", "Understood"] }
```
