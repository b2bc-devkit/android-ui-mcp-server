# ui_launch_app

Uruchom aplikację na urządzeniu Android według nazwy pakietu.

## Opis

Uruchamia podaną aplikację używając menedżera pakietów do znalezienia i uruchomienia jej głównej aktywności launchera. Odpowiednik stuknięcia ikony aplikacji na ekranie głównym.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| packageName | string | ✓ | Nazwa pakietu aplikacji do uruchomienia, np. `com.example.myapp` |
| serial | string | | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Przykłady

```json
{ "packageName": "com.example.myapp" }
```
