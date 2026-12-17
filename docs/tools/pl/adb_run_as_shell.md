# adb_run_as_shell

Wykonaj polecenie powłoki na urządzeniu używając Android `run-as` (kontekst UID aplikacji).

## Opis

Uruchamia polecenie powłoki tak, jakby zostało wykonane przez samą aplikację, w jej własnym kontekście UID. Jest to przydatne do odczytu plików prywatnych aplikacji, dostępu do wewnętrznej pamięci aplikacji lub uruchamiania programów dołączonych do aplikacji.

> **Uwaga**: `run-as` działa tylko dla aplikacji debugowalnych. Wersje release lub aplikacje systemowe mogą to odrzucić.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| command | string | ✓ | Polecenie powłoki do wykonania w kontekście run-as |
| package | string | ✓ | Nazwa pakietu Android, w którego kontekście uruchomić, np. `com.example.myapp` |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "command": "ls files"
}
```
<!-- TOOL_EXAMPLES_END -->
