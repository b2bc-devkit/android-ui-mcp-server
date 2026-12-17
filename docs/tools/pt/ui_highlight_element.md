# ui_highlight_element

Destacar visualmente um elemento de UI na tela do dispositivo.

## Descrição

Desenha uma sobreposição ou borda colorida em um elemento de UI identificado por XPath. Útil para depuração por captura de tela — tire uma captura de tela após destacar para confirmar visualmente qual elemento foi direcionado.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| selector | string | ✓ | Seletor XPath identificando o elemento a destacar |
| serial | string | | Serial opcional do dispositivo |

## Exemplos

```json
{ "selector": "//node[@text='Login']" }
```
