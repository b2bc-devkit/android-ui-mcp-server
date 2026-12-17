# ui_webview

Interagir com conteúdo WebView usando o Chrome DevTools Protocol (CDP).

## Descrição

Fornece uma interface de múltiplos comandos para automatizar conteúdo web dentro de WebViews Android. Suporta conectar a um WebView específico por nome de pacote, executar JavaScript, consultar elementos DOM, navegar, tirar capturas de tela e ler logs do console.

Esta ferramenta permite a automação de conteúdo web que não é acessível através do UIAutomator padrão, incluindo aplicativos híbridos, navegadores in-app, React Native, Cordova e outras frameworks de UI baseadas na web.

## Parâmetros

<!-- TOOL_PARAMETERS_START -->
| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|----------|-------------|
| command | string | ✓ | Um de: `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog` |
| limit | number |  | Número de linhas de log recentes para `getConsoleLog` |
| packageName | string |  | Nome do pacote para `connect`. Se omitido, o primeiro WebView disponível é conectado automaticamente |
| script | string |  | Código JavaScript para `evaluate` |
| selector | string |  | Seletor CSS para `querySelector` / `click` |
| serial | string |  | Serial opcional do dispositivo |
| text | string |  | Texto para `type` / `findByText` |
| url | string |  | URL para `navigate` |
<!-- TOOL_PARAMETERS_END -->

## Comandos

| Comando | Descrição |
|---------|-----------|
| `list` | Listar todos os WebViews disponíveis para depuração |
| `connect` | Conectar a um WebView específico (por nome de pacote) |
| `disconnect` | Desconectar do WebView atual |
| `querySelector` | Encontrar elemento por seletor CSS |
| `click` | Clicar em elemento por seletor CSS |
| `type` | Digitar texto no elemento fococado |
| `evaluate` | Executar JavaScript e retornar o resultado |
| `getText` | Obter todo o conteúdo de texto da página |
| `findByText` | Encontrar elementos contendo texto específico |
| `screenshot` | Tirar captura de tela do conteúdo do WebView |
| `getSource` | Obter o código-fonte HTML completo da página |
| `navigate` | Navegar para uma URL |
| `getConsoleLog` | Obter entradas de log do console capturadas |
| `clearConsoleLog` | Limpar o buffer de log do console |

## Exemplos

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
