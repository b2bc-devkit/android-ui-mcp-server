# ui_dismiss_dialog

Encuentra y hace clic automáticamente en un botón de un diálogo o ventana emergente de permisos.

## Descripción

Escanea la jerarquía de UI en busca de etiquetas comunes de botones de diálogo/ventana emergente y hace clic en el apropiado. Esta herramienta maneja diálogos de permisos del sistema, diálogos de confirmación y diálogos de alerta personalizados sin necesidad de conocer el texto exacto del botón.

### Conjuntos de Etiquetas Integrados

- **Aceptar** (predeterminado): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Rechazar**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Las etiquetas personalizadas se verifican antes que los conjuntos integrados.

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| buttonText | string |  | Texto del botón del diálogo a pulsar (por defecto "OK") |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
