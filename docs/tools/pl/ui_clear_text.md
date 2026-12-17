# ui_clear_text

Wyczyść tekst z pola wejściowego według selektora (natywny interfejs lub DOM WebView).

## Opis

W **trybie natywnym**: lokalizuje pole według selektora, klika je, zaznacza cały tekst i usuwa go. Jeśli selektor nie pasuje, automatycznie próbuje znaleźć aktualnie aktywny `EditText` jako rozwiązanie zapasowe.

W **trybie WebView** (`webview: true`): czyści tekst w połączonym DOM WebView używając selektora CSS.

### Formaty selektorów (tryb natywny)

| Format | Przykład |
|--------|----------|
| Zwykły tekst (aktualna wartość pola) | `Hello World` |
| Resource ID | `@id:com.example:id/emailInput` |
| Nazwa klasy | `@class:android.widget.EditText` |
| Content description | `@desc:Email address` |
| XPath | `//node[@text='...']` |

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| selector | string | ✓ | Selektor (zobacz formaty powyżej). Dla trybu WebView użyj selektora CSS. |
| webview | boolean | | Jeśli `true`, wyczyść tekst w połączonym DOM WebView używając selektora CSS |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{ "selector": "@id:com.example:id/emailInput" }
```

```json
{ "selector": "#email-input", "webview": true }
```
