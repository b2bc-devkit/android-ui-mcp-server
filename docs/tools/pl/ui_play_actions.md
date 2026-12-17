# ui_play_actions

Odtwórz wcześniej nagraną sekwencję akcji interfejsu.

## Opis

Odtwarza listę akcji interfejsu (kliknięcia, stuknięcia, przesunięcia, wprowadzanie tekstu, naciśnięcia klawiszy, oczekiwania) na urządzeniu. Akcje mogą być podane bezpośrednio lub załadowane z wcześniej zapisanej sesji nagraniowej.

Akcje są odtwarzane w kolejności z ich oryginalnym czasem (z opcjonalnym mnożnikiem szybkości).

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| actions | array<object> | ✓ | Tablica obiektów akcji do odtworzenia |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Format akcji

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "actions": [
    {
      "type": "click",
      "xpath": "//node[@text='Login']"
    }
  ]
}
```
<!-- TOOL_EXAMPLES_END -->
