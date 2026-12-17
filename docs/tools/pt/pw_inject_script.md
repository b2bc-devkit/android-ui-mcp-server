# pw_inject_script

Injetar e executar JavaScript no WebView conectado via Chrome DevTools Protocol.

## Descrição

Executa código JavaScript arbitrário no contexto da página do WebView usando o `Runtime.evaluate` do CDP. Suporta `await` para operações assíncronas. Ao contrário de `pw_eval`, o script é executado diretamente sem envolvimento em IIFE, dando controle total sobre o contexto de execução.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| script | string | ✓ | — | Código JavaScript a executar. Pode usar `await` |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView quando múltiplos WebViews estão presentes |

## Notas

- O script é executado no contexto da página do WebView com acesso a `window`, `document`, etc.
- Suporta `await` no nível superior (o CDP trata a avaliação assíncrona)
- O valor de retorno é serializado e retornado como resultado

## Exemplos

```json
{ "script": "document.querySelector('#counter').textContent" }
```

```json
{ "script": "const res = await fetch('/api/status'); return await res.json();" }
```
