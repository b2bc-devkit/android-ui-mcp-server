# pw_wait_for_network_idle

Aguardar até que o WebView não tenha requisições XHR ou fetch pendentes.

## Descrição

Monitora as requisições de rede ativas do WebView conectado e resolve quando não há requisições XHR ou fetch pendentes pelo tempo de inatividade especificado. Útil para aguardar após navegação de página ou ações que disparam atividade de rede.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| timeout | number | | 10000 | Tempo máximo de espera em milissegundos |
| idleTime | number | | 500 | Duração mínima sem requisições pendentes para considerar a rede inativa (ms) |
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |

## Notas

- Monitora apenas XHR e fetch — não rastreia WebSockets ou outros protocolos
- Use após navegação ou cliques em botões que disparam chamadas de API
- Aumente `timeout` para condições de rede lentas

## Exemplos

```json
{}
```

```json
{ "timeout": 15000, "idleTime": 1000 }
```
