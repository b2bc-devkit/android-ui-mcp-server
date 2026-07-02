# adb_run_as_shell

Wykonaj polecenie powłoki na urządzeniu używając Android `run-as` (kontekst UID aplikacji).

## Opis

Uruchamia polecenie powłoki tak, jakby zostało wykonane przez samą aplikację, w jej własnym kontekście UID. Jest to przydatne do odczytu plików prywatnych aplikacji, dostępu do wewnętrznej pamięci aplikacji lub uruchamiania programów dołączonych do aplikacji.

> **Uwaga**: `run-as` działa tylko dla aplikacji debugowalnych. Wersje release lub aplikacje systemowe mogą to odrzucić.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| packageName | string | ✓ | Nazwa pakietu Android, w którego kontekście uruchomić, np. `com.example.myapp` |
| command | string | ✓ | Polecenie powłoki do wykonania w kontekście run-as |
| serial | string | | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Przykłady

```json
{
  "packageName": "com.example.myapp",
  "command": "ls /data/user/0/com.example.myapp/files"
}
```

```json
{
  "packageName": "com.example.myapp",
  "command": "cat /data/user/0/com.example.myapp/shared_prefs/settings.xml"
}
```
