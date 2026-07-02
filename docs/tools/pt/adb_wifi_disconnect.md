# adb_wifi_disconnect

Desconectar de um dispositivo ADB WiFi.

## Descrição

Desconecta uma conexão ADB WiFi ativa. Se nenhum IP for fornecido, desconecta de todos os dispositivos WiFi conectados.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| ip | string | | — | Endereço IP para desconectar. Omita para desconectar de todos os dispositivos WiFi. |
| port | number | | 5555 | Porta ADB |

## Exemplos

Desconectar de um dispositivo específico:
```json
{ "ip": "192.168.1.100" }
```

Desconectar de todos os dispositivos WiFi:
```json
{}
```
