# pw_select_react_component

Sélectionner un composant React dans le WebView avec un sélecteur react=.

## Description

Recherche et sélectionne un composant React dans le WebView connecté en utilisant la syntaxe de sélecteur `react=` de Playwright. Renvoie des informations sur l'instance du composant, ses props et son nœud DOM. Utile comme première étape avant d'interagir avec des éléments spécifiques à React.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Description |
|-----------|------|----------|-------------|
| selector | string | ✓ | Sélecteur de style Playwright |
| serial | string |  | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Les noms de composants sont sensibles à la casse
- Les filtres de props (`[prop=value]`) sont optionnels
- Utilisez `pw_get_react_tree` d'abord pour découvrir les noms de composants

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
