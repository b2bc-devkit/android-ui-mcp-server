# ui_dismiss_dialog

Encontrar e clicar automaticamente em um botão em um diálogo ou popup de permissão.

## Descrição

Escaneia a hierarquia de UI em busca de rótulos comuns de botões de diálogo/popup e clica no apropriado. Esta ferramenta lida com diálogos de permissão do sistema, diálogos de confirmação e diálogos de alerta personalizados sem precisar saber o texto exato do botão.

### Conjuntos de Rótulos Integrados

- **Aceitar** (padrão): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Rejeitar**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Rótulos personalizados são verificados antes dos conjuntos integrados.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| buttonText | string |  | Texto do botão do diálogo a clicar (padrão "OK") |
| serial | string |  | Serial do dispositivo opcional |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
