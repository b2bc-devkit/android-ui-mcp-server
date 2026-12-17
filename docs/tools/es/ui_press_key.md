# ui_press_key

Envía un evento de tecla al dispositivo Android.

## Descripción

Envía un evento `KEYCODE_*` vía `adb shell input keyevent`. Soporta teclas nombradas (p. ej., `home`, `back`, `enter`, `volume_up`) y códigos de tecla numéricos directos.

### Nombres de Teclas Comunes

| Tecla | Descripción |
|-----|-------------|
| `home` | Botón Home (KEYCODE_HOME) |
| `back` | Botón Atrás (KEYCODE_BACK) |
| `enter` | Tecla Enter |
| `space` | Barra espaciadora |
| `delete` / `backspace` | Borrar/retroceso |
| `volume_up` / `volume_down` | Teclas de volumen |
| `power` | Botón de encendido |
| `dpad_up/down/left/right` | Navegación D-pad |
| `copy` / `paste` / `cut` | Atajos de portapapeles |
| `screenshot` | Tecla de captura de pantalla |
| `app_switch` | Tecla de aplicaciones recientes |
| `escape` | Tecla Escape |

## Parámetros

<!-- TOOL_PARAMETERS_START -->
| Parámetro | Tipo | Requerido | Descripción |
|-----------|------|----------|-------------|
| keycode | string | ✓ | Nombre de tecla (ver tabla) o un código de tecla Android numérico |
| serial | string |  | Número de serie opcional del dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Ejemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
