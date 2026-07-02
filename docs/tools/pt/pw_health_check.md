# pw_health_check

Verifica a saúde e a capacidade de resposta do WebView e da página.

## Descrição

Executa uma sonda de saúde leve no WebView que verifica o estado de carregamento da página, a presença do React, a prontidão do DOM, o título e a URL. Mede o tempo de resposta de ida e volta. Útil para diagnosticar se o WebView está respondendo antes de executar outras ferramentas `pw_*`.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| packageName | string | | — | Nome do pacote opcional para seleção explícita de WebView |
| timeoutMs | number | | 30000 | Tempo limite RPC em milissegundos |

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Reporta `pageLoaded`, `hasReact`, `domReady`, `title`, `url` e `lastResponseMs`
- Use para diagnosticar por que as ferramentas `pw_*` atingem o tempo limite

## Exemplos

```json
{}
```

```json
{ "packageName": "com.example.app" }
```
