# pw_clearConsoleLog

Limpar o buffer de logs de console capturado para o WebView conectado.

## Descrição

Redefine o buffer de logs de console na memória que acumula entradas do WebView conectado. Após a limpeza, `pw_getConsoleLog` retornará apenas entradas registradas após esta chamada.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | Nome do pacote opcional (reservado para uso futuro) |

## Exemplos

```json
{}
```
