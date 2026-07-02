# ui_swipe

Wykonaj gest przesunięcia na ekranie urządzenia Android.

## Opis

Symuluje przesunięcie z jednej współrzędnej do drugiej. Może być używane do przewijania, przesuwania kart, odrzucania powiadomień i innych interakcji opartych na gestach.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| startX | number | ✓ | Początkowa współrzędna X w pikselach |
| startY | number | ✓ | Początkowa współrzędna Y w pikselach |
| endX | number | ✓ | Końcowa współrzędna X w pikselach |
| endY | number | ✓ | Końcowa współrzędna Y w pikselach |
| duration | number | | Czas trwania przesunięcia w milisekundach (domyślnie: 300) |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

Przesunięcie w górę (przewinięcie w dół):
```json
{ "startX": 540, "startY": 1400, "endX": 540, "endY": 400 }
```

Przesunięcie w prawo (powrót):
```json
{ "startX": 50, "startY": 960, "endX": 900, "endY": 960, "duration": 200 }
```
