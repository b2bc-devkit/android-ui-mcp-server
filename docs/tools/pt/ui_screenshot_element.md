# ui_screenshot_element

Tirar uma captura de tela de um elemento de UI específico.

## Descrição

Captura apenas a área da tela ocupada pelo elemento de UI identificado pelo seletor XPath fornecido. Retorna um PNG codificado em base64 da região recortada do elemento.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Descrição |
|-----------|------|------------|-----------|
| selector | string | ✓ | Seletor XPath para identificar o elemento |
| serial | string | | Serial opcional do dispositivo |

## Exemplos

```json
{ "selector": "//node[@resource-id='com.example:id/profileImage']" }
```

```json
{ "selector": "//node[@text='Submit']" }
```
