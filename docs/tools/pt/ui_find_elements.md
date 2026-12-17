# ui_find_elements

Encontrar todos os elementos de UI correspondentes a critérios fornecidos na hierarquia de visualização atual.

## Descrição

Busca na hierarquia de UI do UIAutomator2 (ou DOM do WebView) por elementos correspondentes a um ou mais critérios. Suporta filtros por XPath, nome de classe, texto, resource ID, descrição de conteúdo, nome do pacote e clicabilidade.

Quando `webview: true`, consulta o DOM do WebView conectado usando um seletor CSS.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| xpath | string | | Expressão XPath bruta. Elementos são tags `<node>`: `//node[@class="..."]` |
| className | string | | Nome de classe Android, ex.: `android.widget.Button` |
| text | string | | Correspondência exata de texto |
| textContains | string | | Correspondência parcial de texto (substring) |
| resourceId | string | | Resource ID, ex.: `com.example:id/submit` |
| contentDesc | string | | Descrição de conteúdo / rótulo de acessibilidade |
| packageName | string | | Filtro por nome do pacote, ex.: `com.example.app` |
| clickable | boolean | | Retornar apenas elementos clicáveis |
| maxResults | number | | Máximo de elementos a retornar (padrão: 50) |
| webview | boolean | | Buscar no DOM do WebView conectado em vez da UI nativa |
| cssSelector | string | | Seletor CSS para o modo WebView (usado quando `webview: true`) |
| serial | string | | Serial do dispositivo opcional (apenas modo UI nativa) |

## Exemplos

Encontrar todos os botões:
```json
{ "className": "android.widget.Button" }
```

Encontrar por texto:
```json
{ "text": "Login" }
```

Encontrar no WebView por CSS:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
