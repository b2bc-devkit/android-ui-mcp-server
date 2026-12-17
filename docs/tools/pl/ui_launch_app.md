# ui_launch_app

Uruchom aplikację na urządzeniu Android według nazwy pakietu.

## Opis

Uruchamia podaną aplikację używając menedżera pakietów do znalezienia i uruchomienia jej głównej aktywności launchera. Odpowiednik stuknięcia ikony aplikacji na ekranie głównym.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| package | string | ✓ | Nazwa pakietu aplikacji do uruchomienia, np. `com.example.myapp` |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
