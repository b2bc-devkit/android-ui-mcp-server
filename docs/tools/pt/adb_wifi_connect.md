# adb_wifi_connect

Conectar a um dispositivo Android via ADB WiFi.

## Descrição

Estabelece uma conexão ADB com um dispositivo pela rede. O dispositivo deve ter **Depuração sem fio** (Android 11+) ou **ADB over WiFi** ativado nas Opções de Desenvolvedor.

Tanto `ip` quanto `host` podem ser usados de forma intercambiável.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| ip | string | (ou host) | — | Endereço IP do dispositivo, ex.: `192.168.1.100`. Pode incluir porta: `192.168.1.100:5555`. Alias para `host`. |
| host | string | (ou ip) | — | Nome do host ou endereço IP do dispositivo. Alias para `ip`. |
| port | number | | 5555 | Porta ADB no dispositivo |

## Exemplos

```json
{ "ip": "192.168.1.100" }
```

```json
{ "host": "192.168.1.100", "port": 5555 }
```
