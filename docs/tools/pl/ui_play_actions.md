# ui_play_actions

Odtwórz wcześniej nagraną sekwencję akcji interfejsu.

## Opis

Odtwarza listę akcji interfejsu (kliknięcia, stuknięcia, przesunięcia, wprowadzanie tekstu, naciśnięcia klawiszy, oczekiwania) na urządzeniu. Akcje mogą być podane bezpośrednio lub załadowane z wcześniej zapisanej sesji nagraniowej.

Akcje są odtwarzane w kolejności z ich oryginalnym czasem (z opcjonalnym mnożnikiem szybkości).

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| actions | array | (lub sessionId) | Tablica obiektów akcji do odtworzenia |
| sessionId | string | (lub actions) | ID wcześniej nagranej sesji do odtworzenia |
| speedMultiplier | number | | Współczynnik szybkości odtwarzania (np. `2` = 2× szybciej, `0.5` = pół szybkości) |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Format akcji

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Przykłady

```json
{
  "sessionId": "session-abc123",
  "speedMultiplier": 1.5
}
```
