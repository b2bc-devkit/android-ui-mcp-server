# pw_wait_for_text_change

Attend que le texte d'un élément remplisse les conditions contains/notContains.

## Description

Sonde le contenu textuel d'un élément dans un WebView à des intervalles configurables jusqu'à ce qu'une condition soit remplie : soit que le texte contienne une chaîne spécifique (`containsText`), soit que le texte ne contienne plus une chaîne spécifique (`notContainsText`). Les deux conditions peuvent être combinées. Le sondage continue jusqu'à l'expiration du délai.

## Paramètres

| Paramètre | Type | Requis | Défaut | Description |
|-----------|------|----------|---------|-------------|
| selector | string | | body | Sélecteur cible à observer pour le texte |
| containsText | string | | — | Attend que le texte contienne cette chaîne |
| notContainsText | string | | — | Attend que le texte ne contienne plus cette chaîne |
| timeoutMs | number | yes | — | Temps d'attente maximum en millisecondes |
| pollIntervalMs | number | | 3000 | Intervalle de sondage en millisecondes |
| packageName | string | | — | Nom de package optionnel pour la sélection explicite du WebView |

## Notes

- Nécessite une connexion WebView active (utilisez d'abord `ui_webview connect` ou un outil `pw_*`)
- Au moins un des paramètres `containsText` ou `notContainsText` doit être fourni
- Les deux conditions peuvent être combinées — le sondage s'arrête lorsque les deux sont satisfaites
- Retourne `matched: false` (avec `success: true`) si le délai expire sans correspondance

## Exemples

```json
{
  "selector": ".status",
  "containsText": "Ready",
  "timeoutMs": 30000
}
```

```json
{
  "selector": "#modal",
  "notContainsText": "Loading",
  "timeoutMs": 60000,
  "pollIntervalMs": 1000
}
```
