# ui_wait_for_activity

Esperar até que uma Activity Android específica se torne a Activity em primeiro plano.

## Descrição

Verifica a Activity em primeiro plano em intervalos regulares até que corresponda ao nome de Activity esperado ou o tempo limite seja atingido. Útil para aguardar após um evento de navegação antes de interagir com a nova tela.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| activity | string | ✓ | Nome da Activity a aguardar, ex.: `com.example.app/.MainActivity` ou apenas `.MainActivity` |
| serial | string |  | Serial opcional do dispositivo |
| timeoutMs | number |  | Tempo máximo de espera em milissegundos |
<!-- TOOL_PARAMETERS_END -->

## Exemplos

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
