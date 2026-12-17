# pw_eval

Avaliar uma expressão JavaScript no contexto do WebView conectado.

## Descrição

Executa JavaScript dentro do WebView através do motor de automação Playwright injetado. Valores de expressão única são passados como estão. Código com múltiplas instruções ou contendo declarações de variáveis (`var`/`let`/`const`) ou instruções `return` é automaticamente envolvido em uma IIFE (`(function(){...})()`), a menos que a expressão já comece com uma.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| expression | string | ✓ | — | Expressão JavaScript a avaliar |
| timeoutMs | number | | 30000 | Timeout de RPC CDP em milissegundos. Aumente para scripts que produzem resultados lentamente |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- O valor de retorno é serializado para JSON
- Use `pw_inject_script` para scripts mais complexos que precisam de `await` no nível superior
- O auto-envolvimento em IIFE trata a maioria dos casos de múltiplas instruções automaticamente

## Exemplos

```json
{ "expression": "document.title" }
```

```json
{ "expression": "const items = Array.from(document.querySelectorAll('li')); return items.map(el => el.textContent);" }
```
