# ui_swipe

Realizar um gesto de deslizar na tela do dispositivo Android.

## Descrição

Simula um deslize de uma coordenada para outra. Pode ser usado para rolar, deslizar cartões, descartar notificações e outras interações baseadas em gestos.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| startX | number | ✓ | Coordenada X inicial em pixels |
| startY | number | ✓ | Coordenada Y inicial em pixels |
| endX | number | ✓ | Coordenada X final em pixels |
| endY | number | ✓ | Coordenada Y final em pixels |
| duration | number | | Duração do deslize em milissegundos (padrão: 300) |
| serial | string | | Serial opcional do dispositivo |

## Exemplos

Deslizar para cima (rolar para baixo):
```json
{ "startX": 540, "startY": 1400, "endX": 540, "endY": 400 }
```

Deslizar para a direita (voltar):
```json
{ "startX": 50, "startY": 960, "endX": 900, "endY": 960, "duration": 200 }
```
