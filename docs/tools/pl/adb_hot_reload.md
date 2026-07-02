# adb_hot_reload

Hot reload przebudowanego APK, zachowując dane i uprawnienia aplikacji.

## Opis

Instaluje nowy APK ponad istniejącą instalacją (zachowując dane i uprawnienia aplikacji), a następnie zatrzymuje i ponownie uruchamia aplikację. Jest to szybsze niż pełna reinstalacja i pozwala uniknąć utraty danych użytkownika lub konieczności ponownego nadawania uprawnień.

Narzędzie buforuje ostatnio używane `apkPath` i `packageName` w pamięci przez cały czas trwania sesji serwera MCP. Przy powtórzonych wywołaniach w tej samej sesji możesz pominąć oba parametry, a buforowane wartości zostaną ponownie użyte — po prostu wywołaj `adb_hot_reload` bez argumentów po pierwszym wywołaniu.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| apkPath | string | (pierwsze wywołanie) | Ścieżka do przebudowanego pliku APK. Opcjonalne, jeśli podano wcześniej — ostatnio używana ścieżka jest buforowana automatycznie. |
| packageName | string | (pierwsze wywołanie) | Nazwa pakietu aplikacji. Wymagane przy pierwszym wywołaniu; buforowane dla kolejnych wywołań. |
| serial | string | | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Uwagi

- Jeśli aplikacja nie została jeszcze zainstalowana, narzędzie wykonuje nową instalację.
- Buforowanie trwa tylko przez bieżącą sesję serwera MCP; uruchom ponownie serwer, aby zresetować.

## Przykłady

Pierwsze wywołanie:
```json
{
  "apkPath": "/path/to/app/build/outputs/apk/debug/app-debug.apk",
  "packageName": "com.example.myapp"
}
```

Kolejne wywołania — ponowne uruchomienie z buforowaną ścieżką:
```json
{}
```
