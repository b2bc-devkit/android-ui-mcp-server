# adb_hot_reload

Hot reload przebudowanego APK, zachowując dane i uprawnienia aplikacji.

## Opis

Instaluje nowy APK ponad istniejącą instalacją (zachowując dane i uprawnienia aplikacji), a następnie zatrzymuje i ponownie uruchamia aplikację. Jest to szybsze niż pełna reinstalacja i pozwala uniknąć utraty danych użytkownika lub konieczności ponownego nadawania uprawnień.

Narzędzie buforuje ostatnio używane `apkPath` i `packageName` w pamięci przez cały czas trwania sesji serwera MCP. Przy powtórzonych wywołaniach w tej samej sesji możesz pominąć oba parametry, a buforowane wartości zostaną ponownie użyte — po prostu wywołaj `adb_hot_reload` bez argumentów po pierwszym wywołaniu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| apkPath | string |  | Local path to the rebuilt APK. Optional after the first call — the last used path per package is cached for the server session |
| package | string |  | Nazwa pakietu aplikacji. Wymagane przy pierwszym wywołaniu; buforowane dla kolejnych wywołań. |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Jeśli aplikacja nie została jeszcze zainstalowana, narzędzie wykonuje nową instalację.
- Buforowanie trwa tylko przez bieżącą sesję serwera MCP; uruchom ponownie serwer, aby zresetować.

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
