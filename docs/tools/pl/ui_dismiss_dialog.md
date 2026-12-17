# ui_dismiss_dialog

Automatycznie znajdź i kliknij przycisk w oknie dialogowym lub wyskakującym oknie uprawnień.

## Opis

Skanuje hierarchię interfejsu w poszukiwaniu typowych etykiet przycisków okien dialogowych/wyskakujących i klika odpowiedni. To narzędzie obsługuje systemowe okna uprawnień, okna potwierdzenia i niestandardowe okna alertów bez konieczności znajomości dokładnego tekstu przycisku.

### Wbudowane zestawy etykiet

- **Akceptuj** (domyślnie): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Odrzuć**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Niestandardowe etykiety są sprawdzane przed wbudowanymi zestawami.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| buttonText | string |  | Tekst przycisku dialogu do kliknięcia (domyślnie "OK") |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
