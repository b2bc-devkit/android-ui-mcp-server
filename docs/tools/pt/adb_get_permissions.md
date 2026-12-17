# adb_get_permissions

Listar todas as permissões declaradas e solicitadas por um pacote, incluindo o status de concessão.

## Descrição

Retorna todas as permissões declaradas no `AndroidManifest.xml` do aplicativo, se cada uma foi concedida ou negada, e o tipo de permissão (`dangerous`, `normal`, `signature`, ou `unknown`).

Útil para depurar problemas relacionados a permissões sem ler o ruído do logcat.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Nome do pacote, ex.: `com.example.app` |
| serial | string | | Número de série do dispositivo (opcional, usa o primeiro dispositivo se omitido) |

## Exemplos

```json
{ "packageName": "com.example.app" }
```
