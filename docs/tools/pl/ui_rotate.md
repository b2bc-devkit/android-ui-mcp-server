# ui_rotate

Obróć ekran urządzenia.

## Opis

Ustawia orientację ekranu na pionową, poziomą lub tryb automatycznego obracania.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| direction | string | ✓ | Docelowy kierunek obrotu. Dozwolone wartości: `portrait`, `landscape`, `reverse-portrait`, `reverse-landscape`. |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "direction": "landscape"
}
```
<!-- TOOL_EXAMPLES_END -->
