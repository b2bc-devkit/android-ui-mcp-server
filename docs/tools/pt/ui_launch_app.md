# ui_launch_app

Iniciar um aplicativo no dispositivo Android pelo nome do pacote.

## Descrição

Inicia o aplicativo fornecido usando o gerenciador de pacotes para encontrar e iniciar sua Activity principal de launcher. Equivalente a tocar no ícone do aplicativo na tela inicial.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| package | string | ✓ | Nome do pacote do aplicativo a iniciar, ex.: `com.example.myapp` |
| serial | string |  | Serial opcional do dispositivo quando vários dispositivos estão conectados |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
