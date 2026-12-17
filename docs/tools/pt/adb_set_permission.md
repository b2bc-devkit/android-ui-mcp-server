# adb_set_permission

Conceder ou revogar uma permissão de tempo de execução do Android para um aplicativo instalado.

## Descrição

Usa `adb shell pm grant/revoke <package> <permission>` internamente. A permissão deve estar declarada no `AndroidManifest.xml` do aplicativo. Esta ferramenta funciona apenas para permissões do tipo `dangerous` (permissões de tempo de execução); permissões normal e signature não podem ser alteradas desta forma.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Nome do pacote do aplicativo, ex.: `com.example.myapp` |
| permission | string | ✓ | — | Nome completo da permissão, ex.: `android.permission.CAMERA` |
| action | string | | `grant` | `grant` para permitir a permissão, `revoke` para negá-la |
| serial | string | | — | Serial do dispositivo opcional quando múltiplos dispositivos estão conectados |

## Exemplos

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
