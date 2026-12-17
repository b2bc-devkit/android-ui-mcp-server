# ui_swipe

Realizar um gesto de deslizar na tela do dispositivo Android.

## Descrição

Simula um deslize de uma coordenada para outra. Pode ser usado para rolar, deslizar cartões, descartar notificações e outras interações baseadas em gestos.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| durationMs | number |  | Duração do deslize em milissegundos (padrão: 300) |
| serial | string |  | Serial opcional do dispositivo |
| x1 | number | ✓ | Coordenada X inicial em pixels |
| x2 | number | ✓ | Coordenada X final em pixels |
| y1 | number | ✓ | Coordenada Y inicial em pixels |
| y2 | number | ✓ | Coordenada Y final em pixels |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x1": 540,
  "y1": 1400,
  "x2": 540,
  "y2": 400
}
```
<!-- TOOL_EXAMPLES_END -->
