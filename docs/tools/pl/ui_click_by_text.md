# ui_click_by_text

Kliknij natywny element interfejsu dopasowując jego widoczny tekst.

## Opis

Przeszukuje aktualną hierarchię interfejsu w poszukiwaniu elementu, którego tekst lub content description pasuje do podanego ciągu, a następnie klika go. Obsługuje dokładne i częściowe dopasowanie tekstu.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| text | string | ✓ | — | Tekst do dopasowania |
| exact | boolean | | true | Jeśli `true`, tekst musi pasować dokładnie. Jeśli `false`, używane jest dopasowanie częściowe. |
| includeContentDescription | boolean | | true | Przeszukuj również w `contentDescription` / etykiecie dostępności |
| clickableOnly | boolean | | true | Dopasuj tylko elementy oznaczone jako klikalne |
| serial | string | | — | Opcjonalny numer seryjny urządzenia |

## Przykłady

Dokładne dopasowanie:
```json
{ "text": "Sign In" }
```

Częściowe dopasowanie:
```json
{ "text": "Sign", "exact": false }
```
