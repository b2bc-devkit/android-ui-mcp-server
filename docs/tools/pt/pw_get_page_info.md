# pw_get_page_info

Obtém a URL e o título atuais da página do WebView conectado.

## Descrição

Ao contrário de `pw_eval`, esta ferramenta NÃO requer eval de JavaScript e funciona mesmo quando Content-Security-Policy (CSP) bloqueia `unsafe-eval`. Usa o comando CDP `Page.getNavigationHistory`, que é uma chamada privilegiada do DevTools. Também reporta `cspBlocking`, que indica se a página está usando um CSP que impediria as ferramentas `pw_*` baseadas em eval de funcionar.

Útil para:
- Detectar a URL atual em uma SPA (aplicação de página única) que usa roteamento por hash ou por histórico
- Obter o título da página sem executar JavaScript
- Diagnosticar por que as ferramentas `pw_*` atingem o tempo limite (bloqueio por CSP)

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| serial | string |  | Serial opcional do dispositivo |
<!-- TOOL_PARAMETERS_END -->

## Notas

- Requer uma conexão ativa de WebView (use `ui_webview connect` ou qualquer ferramenta `pw_*` primeiro)
- Não executa JavaScript — funciona mesmo sob CSP estrito
- Reporta `url`, `title` e `cspBlocking`

## Exemplos

```json
{}
```
