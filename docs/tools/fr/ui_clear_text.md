# ui_clear_text

Effacer le texte d'un champ de saisie par sélecteur (UI native ou DOM WebView).

## Description

En **mode natif** : résout le champ par sélecteur, clique dessus, sélectionne tout le texte et le supprime. Si le sélecteur ne correspond pas, recherche automatiquement l'`EditText` actuellement focalisé comme solution de repli.

En **mode WebView** (`webview: true`) : efface le texte dans le DOM du WebView connecté en utilisant un sélecteur CSS.

### Formats de sélecteur (mode natif)

| Format | Exemple |
|--------|---------|
| Texte simple (valeur actuelle du champ) | `Hello World` |
| Resource ID | `@id:com.example:id/emailInput` |
| Nom de classe | `@class:android.widget.EditText` |
| Description de contenu | `@desc:Adresse e-mail` |
| XPath | `//node[@text='...']` |

## Paramètres

| Paramètre | Type | Requis | Description |
|-----------|------|--------|-------------|
| selector | string | ✓ | Sélecteur (voir les formats ci-dessus). Pour le mode WebView, utilisez un sélecteur CSS. |
| webview | boolean | | Si `true`, effacer le texte dans le DOM du WebView connecté avec un sélecteur CSS |
| serial | string | | Numéro de série optionnel de l'appareil |

## Exemples

```json
{ "selector": "@id:com.example:id/emailInput" }
```

```json
{ "selector": "#email-input", "webview": true }
```
