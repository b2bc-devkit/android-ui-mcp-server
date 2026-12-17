# ui_click_by_text

Clicar em um elemento de UI nativo correspondendo ao seu texto visível.

## Descrição

Busca na hierarquia de UI atual um elemento cujo texto ou descrição de conteúdo corresponda à string fornecida, depois clica nele. Suporta correspondência exata e parcial de texto.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| text | string | ✓ | — | Texto a corresponder |
| exact | boolean | | true | Se `true`, o texto deve corresponder exatamente. Se `false`, correspondência parcial é usada. |
| includeContentDescription | boolean | | true | Buscar também em `contentDescription` / rótulo de acessibilidade |
| clickableOnly | boolean | | true | Correspond apenas elementos marcados como clicáveis |
| serial | string | | — | Serial do dispositivo opcional |

## Exemplos

Correspondência exata:
```json
{ "text": "Sign In" }
```

Correspondência parcial:
```json
{ "text": "Sign", "exact": false }
```
