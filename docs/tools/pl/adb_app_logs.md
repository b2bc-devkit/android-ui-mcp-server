# adb_app_logs

Pobierz ostatnie logi aplikacji z urządzenia Android.

## Opis

Używa `adb logcat` z filtrem tagu do pobrania ostatnich wpisów logów dla danej aplikacji. Zwraca ostatnie wpisy w odwróconej kolejności chronologicznej (najnowsze pierwsze).

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| packageName | string | ✓ | — | Nazwa pakietu aplikacji (np. `com.example.app`) |
| lines | number | | 100 | Liczba wierszy logów do pobrania |
| level | string | | — | Poziom logów: `V`, `D`, `I`, `W`, `E`, `F` |
| serial | string | | — | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{ "packageName": "com.example.app", "lines": 50 }
```

```json
{ "packageName": "com.example.app", "level": "E" }
```
