# adb_wifi_connect

Conectar a um dispositivo Android via ADB WiFi.

## Descrição

Estabelece uma conexão ADB com um dispositivo pela rede. O dispositivo deve ter **Depuração sem fio** (Android 11+) ou **ADB over WiFi** ativado nas Opções de Desenvolvedor.

Tanto `ip` quanto `host` podem ser usados de forma intercambiável.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| host | string | ✓ | Nome do host ou endereço IP do dispositivo. Alias para `ip`. |
| port | number | ✓ | Porta ADB no dispositivo |
| serial | string |  | Serial opcional do dispositivo |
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
