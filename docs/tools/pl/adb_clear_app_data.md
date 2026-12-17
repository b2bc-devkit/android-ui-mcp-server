# adb_clear_app_data

Wyczyść dane użytkownika i pamięć podręczną aplikacji używając `adb shell pm clear`.

## Opis

Odpowiednik przejścia do **Ustawienia → Aplikacje → [Aplikacja] → Wyczyść pamięć**. Aplikacja jest resetowana do stanu fabrycznego: wszystkie pliki, bazy danych, SharedPreferences i pamięć podręczna są usuwane. Aplikacja nie jest odinstalowywana; pozostaje zainstalowana bez danych użytkownika.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| package | string | ✓ | Nazwa pakietu aplikacji do wyczyszczenia, np. `com.example.myapp` |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Ta operacja jest nieodwracalna — wszystkie dane aplikacji zostaną trwale usunięte.
- Aplikacja nie zostanie zatrzymana przed czyszczeniem; Android obsługuje to automatycznie.

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
