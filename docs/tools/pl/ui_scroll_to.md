# ui_scroll_to

Przewiń ekran lub przewijalny kontener, aby przenieść element w widoczny obszar.

## Opis

Przewija w określonym kierunku, aż element docelowy stanie się widoczny, lub przewija do konkretnego elementu zidentyfikowanego przez selektor. Obsługuje natywne przewijalne kontenery interfejsu.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| selector | string | | Selektor XPath elementu docelowego, do którego należy przewinąć |
| direction | string | | Kierunek przewijania: `up`, `down`, `left`, `right` |
| scrollSteps | number | | Liczba kroków przewijania (domyślnie: 5) |
| containerSelector | string | | XPath przewijalnego kontenera (domyślnie pierwszy przewijalny widok) |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

Przewiń w dół, aż element będzie widoczny:
```json
{ "selector": "//node[@text='Footer']", "direction": "down" }
```

Przewiń w lewo na liście poziomej:
```json
{ "direction": "left", "scrollSteps": 3 }
```
