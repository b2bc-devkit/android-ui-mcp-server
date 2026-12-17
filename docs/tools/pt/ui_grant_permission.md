# ui_grant_permission

Conceder uma permissão de tempo de execução a um aplicativo por meio de uma caixa de diálogo do sistema ou ADB.

## Descrição

Tenta conceder uma permissão de tempo de execução a um aplicativo. Primeiro tenta encontrar e clicar no botão apropriado em uma caixa de diálogo de permissão visível. Se nenhuma caixa de diálogo estiver presente, recorre ao `adb shell pm grant`.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| packageName | string | ✓ | Nome do pacote do aplicativo, ex.: `com.example.myapp` |
| permission | string | ✓ | Nome completo da permissão, ex.: `android.permission.CAMERA` |
| serial | string | | Serial opcional do dispositivo |

## Exemplos

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.ACCESS_FINE_LOCATION"
}
```
