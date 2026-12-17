# ui_wait_for_activity

Esperar até que uma Activity Android específica se torne a Activity em primeiro plano.

## Descrição

Verifica a Activity em primeiro plano em intervalos regulares até que corresponda ao nome de Activity esperado ou o tempo limite seja atingido. Útil para aguardar após um evento de navegação antes de interagir com a nova tela.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|------------|--------|-----------|
| activity | string | ✓ | — | Nome da Activity a aguardar, ex.: `com.example.app/.MainActivity` ou apenas `.MainActivity` |
| timeout | number | | 10000 | Tempo máximo de espera em milissegundos |
| interval | number | | 500 | Intervalo de verificação em milissegundos |
| serial | string | | — | Serial opcional do dispositivo |

## Exemplos

```json
{
  "activity": "com.example.app/.DashboardActivity",
  "timeout": 15000
}
```
