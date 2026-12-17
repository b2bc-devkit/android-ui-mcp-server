# ui_get_clickable_elements

Obter todos os elementos interativos (clicáveis/focáveis) da hierarquia de UI atual.

## Descrição

Extrai a hierarquia de UI atual e retorna apenas elementos que são clicáveis ou focáveis, com seus rótulos de texto, resource IDs, descrições de conteúdo e coordenadas centrais de toque.

Use isto quando precisar encontrar rapidamente todos os elementos interativos sem analisar a árvore de UI completa.

## Parâmetros

| Parâmetro | Tipo | Obrigatório | Padrão | Descrição |
|-----------|------|----------|---------|-------------|
| includeFocusable | boolean | | true | Incluir também elementos focáveis que não são explicitamente clicáveis |
| packageName | string | | — | Filtrar por nome do pacote — retornar apenas elementos deste pacote |
| serial | string | | — | Serial do dispositivo (opcional, usa o primeiro dispositivo se omitido) |

## Exemplos

```json
{}
```

```json
{ "packageName": "com.example.app", "includeFocusable": false }
```
