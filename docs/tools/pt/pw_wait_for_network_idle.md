# pw_wait_for_network_idle

Aguardar até que o WebView não tenha requisições XHR ou fetch pendentes.

## Descrição

Monitora as requisições de rede ativas do WebView conectado e resolve quando não há requisições XHR ou fetch pendentes pelo tempo de inatividade especificado. Útil para aguardar após navegação de página ou ações que disparam atividade de rede.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| serial | string |  | — | Serial opcional do dispositivo |
| timeoutMs | number |  | `5000` | Tempo máximo de espera em milissegundos |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Monitora apenas XHR e fetch — não rastreia WebSockets ou outros protocolos
- Use após navegação ou cliques em botões que disparam chamadas de API
- Aumente `timeout` para condições de rede lentas

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
