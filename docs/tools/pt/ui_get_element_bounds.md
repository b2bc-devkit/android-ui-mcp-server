# ui_get_element_bounds

Obter a caixa delimitadora e as coordenadas centrais de um elemento de UI.

## Descrição

Busca na hierarquia de UI um elemento que corresponda aos critérios fornecidos e retorna seus limites na tela (`left`, `top`, `right`, `bottom`) e coordenadas centrais (`centerX`, `centerY`).

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| className | string | | Nome da classe Android, ex.: `android.widget.Button` |
| text | string | | Correspondência exata de texto |
| resourceId | string | | ID do recurso, ex.: `com.example:id/submit` |
| contentDesc | string | | Descrição do conteúdo / rótulo de acessibilidade |
| packageName | string | | Filtro por nome do pacote |
| xpath | string | | XPath bruto, ex.: `//node[@text="OK"]` |
| serial | string | | Serial opcional do dispositivo |

Pelo menos um critério de filtro deve ser fornecido.

## Exemplos

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
