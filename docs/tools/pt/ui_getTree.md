# ui_getTree

Despejar a árvore de acessibilidade completa da UI da tela atual.

## Descrição

Retorna a hierarquia XML bruta do UIAutomator2 de todos os elementos de UI visíveis. Útil para entender a estrutura completa da tela, inspecionar atributos de elementos e construir seletores XPath.

A saída pode ser grande para telas complexas. Use `ui_findElements` ou `ui_getClickableElements` para consultas direcionadas.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| serial | string | | Serial opcional do dispositivo quando vários dispositivos estão conectados |

## Exemplos

```json
{}
```
