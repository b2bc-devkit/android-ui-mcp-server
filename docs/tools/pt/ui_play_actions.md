# ui_play_actions

Reproduzir uma sequência previamente gravada de ações de UI.

## Descrição

Reproduz uma lista de ações de UI (cliques, toques, deslizes, entrada de texto, pressionamentos de tecla, esperas) no dispositivo. As ações podem ser fornecidas diretamente ou carregadas de uma sessão de gravação salva anteriormente.

As ações são reproduzidas em ordem com seu tempo original (com um multiplicador de velocidade opcional).

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| actions | array | (ou sessionId) | Array de objetos de ação a reproduzir |
| sessionId | string | (ou actions) | ID de uma sessão gravada anteriormente para reproduzir |
| speedMultiplier | number | | Fator de velocidade de reprodução (ex.: `2` = 2× mais rápido, `0.5` = metade da velocidade) |
| serial | string | | Serial opcional do dispositivo |

## Formato de Ação

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Exemplos

```json
{
  "sessionId": "session-abc123",
  "speedMultiplier": 1.5
}
```
