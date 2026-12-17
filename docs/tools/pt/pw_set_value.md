# pw_set_value

Definir o valor de um elemento de entrada no WebView usando um seletor no estilo Playwright.

## Descrição

Define diretamente a propriedade `.value` de um elemento de entrada através do motor de automação Playwright injetado e despacha os eventos apropriados (`input`, `change`). Ao contrário de `pw_fill`, isso é de nível mais baixo e pode ignorar alguns manipuladores de eventos no nível do framework.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Seletor no estilo Playwright |
| value | string | ✓ | — | Valor a definir no elemento de entrada |
| timeout | number | | padrão do navegador | Timeout da operação Playwright em milissegundos |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Prefira `pw_fill` para inputs de React/Angular/Vue para disparar adequadamente a detecção de mudanças do framework
- Use `pw_set_value` quando atribuição direta de propriedade for necessária

## Exemplos

```json
{ "selector": "input#quantity", "value": "5" }
```
