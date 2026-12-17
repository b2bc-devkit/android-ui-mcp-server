# pw_wait_for_text_change

Attend que le texte d'un élément remplisse les conditions contains/notContains.

## Description

Sonde le contenu textuel d'un élément dans un WebView à des intervalles configurables jusqu'à ce qu'une condition soit remplie : soit que le texte contienne une chaîne spécifique (`containsText`), soit que le texte ne contienne plus une chaîne spécifique (`notContainsText`). Les deux conditions peuvent être combinées. Le sondage continue jusqu'à l'expiration du délai.

## Paramètres

<!-- TOOL_PARAMETERS_START -->
| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| originalText | string | ✓ | — | Le contenu texte d'origine servant de comparaison |
| selector | string | ✓ | — | Sélecteur cible à observer pour le texte |
| serial | string |  | — | Numéro de série optionnel de l'appareil lorsque plusieurs appareils sont connectés |
| timeoutMs | number |  | `5000` | Temps d'attente maximum en millisecondes |
<!-- TOOL_PARAMETERS_END -->

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Au moins un des paramètres `containsText` ou `notContainsText` doit être fourni
- Les deux conditions peuvent être combinées — le sondage s'arrête lorsque les deux sont satisfaites
- Retourne `matched: false` (avec `success: true`) si le délai expire sans correspondance

## Exemples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button",
  "originalText": "Loading"
}
```
<!-- TOOL_EXAMPLES_END -->
