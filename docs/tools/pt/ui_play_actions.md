# ui_play_actions

Reproduzir uma sequência previamente gravada de ações de UI.

## Descrição

Reproduz uma lista de ações de UI (cliques, toques, deslizes, entrada de texto, pressionamentos de tecla, esperas) no dispositivo. As ações podem ser fornecidas diretamente ou carregadas de uma sessão de gravação salva anteriormente.

As ações são reproduzidas em ordem com seu tempo original (com um multiplicador de velocidade opcional).

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| actions | array<object> | ✓ | Array de objetos de ação a reproduzir |
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Formato de Ação

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "actions": [
    {
      "type": "click",
      "xpath": "//node[@text='Login']"
    }
  ]
}
```
<!-- TOOL_EXAMPLES_END -->
