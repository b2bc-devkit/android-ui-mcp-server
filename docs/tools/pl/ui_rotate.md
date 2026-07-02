# ui_rotate

Obróć ekran urządzenia.

## Opis

Ustawia orientację ekranu na pionową, poziomą lub tryb automatycznego obracania.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| orientation | string | ✓ | `portrait`, `landscape`, `portrait_reverse`, `landscape_reverse` lub `auto` |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
