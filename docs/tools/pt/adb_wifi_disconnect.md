# adb_wifi_disconnect

Desconectar de um dispositivo ADB WiFi.

## Descrição

Desconecta uma conexão ADB WiFi ativa. Se nenhum IP for fornecido, desconecta de todos os dispositivos WiFi conectados.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| host | string | ✓ | Endereço IP para desconectar. Omita para desconectar de todos os dispositivos WiFi. |
| port | number | ✓ | Porta ADB |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
