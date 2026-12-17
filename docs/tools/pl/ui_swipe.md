# ui_swipe

Wykonaj gest przesunięcia na ekranie urządzenia Android.

## Opis

Symuluje przesunięcie z jednej współrzędnej do drugiej. Może być używane do przewijania, przesuwania kart, odrzucania powiadomień i innych interakcji opartych na gestach.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| durationMs | number |  | Czas trwania przesunięcia w milisekundach (domyślnie: 300) |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| x1 | number | ✓ | Początkowa współrzędna X w pikselach |
| x2 | number | ✓ | Końcowa współrzędna X w pikselach |
| y1 | number | ✓ | Początkowa współrzędna Y w pikselach |
| y2 | number | ✓ | Końcowa współrzędna Y w pikselach |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "x1": 540,
  "y1": 1400,
  "x2": 540,
  "y2": 400
}
```
<!-- TOOL_EXAMPLES_END -->
