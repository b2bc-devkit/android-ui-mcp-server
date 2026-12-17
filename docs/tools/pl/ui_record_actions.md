# ui_record_actions

Rozpocznij lub zatrzymaj nagrywanie zdarzeń interakcji z interfejsem na urządzeniu.

## Opis

Rozpoczyna sesję nagraniową, która przechwytuje interakcje użytkownika z interfejsem (stuknięcia, przesunięcia, naciśnięcia klawiszy, wprowadzanie tekstu) ze strumienia zdarzeń urządzenia. Nagranie można następnie odtworzyć za pomocą `ui_play_actions`.

Interakcje fizyczne są przechwytywane przez `getevent`, więc zdarzenia inicjowane przez narzędzia ADB podczas nagrywania również są przechwytywane.

### Akcje

| Akcja | Opis |
|-------|------|
| `start` | Rozpocznij nową sesję nagraniową |
| `stop` | Zakończ aktywną sesję nagraniową i zwróć nagrane akcje |
| `status` | Sprawdź, czy nagrywanie jest aktualnie aktywne |

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| action | string | ✓ | `start`, `stop` lub `status` |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

Rozpocznij nagrywanie:
```json
{ "action": "start" }
```

Zatrzymaj i pobierz akcje:
```json
{ "action": "stop" }
```
