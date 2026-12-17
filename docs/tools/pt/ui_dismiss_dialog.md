# ui_dismiss_dialog

Encontrar e clicar automaticamente em um botão em um diálogo ou popup de permissão.

## Descrição

Escaneia a hierarquia de UI em busca de rótulos comuns de botões de diálogo/popup e clica no apropriado. Esta ferramenta lida com diálogos de permissão do sistema, diálogos de confirmação e diálogos de alerta personalizados sem precisar saber o texto exato do botão.

### Conjuntos de Rótulos Integrados

- **Aceitar** (padrão): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Rejeitar**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Rótulos personalizados são verificados antes dos conjuntos integrados.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| action | string | | `accept` | `accept` clica em Allow/OK/Grant/etc. `reject` clica em Deny/Cancel/etc. |
| customLabels | string[] | | — | Rótulos de botão personalizados a procurar (verificados antes dos rótulos integrados) |
| serial | string | | — | Serial do dispositivo opcional |

## Exemplos

Aceitar um diálogo de permissão:
```json
{}
```

Fechar/cancelar um diálogo:
```json
{ "action": "reject" }
```

Rótulo de botão personalizado:
```json
{ "customLabels": ["Got it", "Understood"] }
```
