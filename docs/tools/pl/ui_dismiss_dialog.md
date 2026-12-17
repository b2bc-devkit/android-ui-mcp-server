# ui_dismiss_dialog

Automatycznie znajdź i kliknij przycisk w oknie dialogowym lub wyskakującym oknie uprawnień.

## Opis

Skanuje hierarchię interfejsu w poszukiwaniu typowych etykiet przycisków okien dialogowych/wyskakujących i klika odpowiedni. To narzędzie obsługuje systemowe okna uprawnień, okna potwierdzenia i niestandardowe okna alertów bez konieczności znajomości dokładnego tekstu przycisku.

### Wbudowane zestawy etykiet

- **Akceptuj** (domyślnie): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **Odrzuć**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

Niestandardowe etykiety są sprawdzane przed wbudowanymi zestawami.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| action | string | | `accept` | `accept` klika Allow/OK/Grant/itp. `reject` klika Deny/Cancel/itp. |
| customLabels | string[] | | — | Niestandardowe etykiety przycisków do wyszukania (sprawdzane przed wbudowanymi etykietami) |
| serial | string | | — | Opcjonalny numer seryjny urządzenia |

## Przykłady

Zaakceptuj okno uprawnień:
```json
{}
```

Odrzuć/anuluj okno dialogowe:
```json
{ "action": "reject" }
```

Niestandardowa etykieta przycisku:
```json
{ "customLabels": ["Got it", "Understood"] }
```
