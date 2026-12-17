# adb_clear_app_data

Wyczyść dane użytkownika i pamięć podręczną aplikacji używając `adb shell pm clear`.

## Opis

Odpowiednik przejścia do **Ustawienia → Aplikacje → [Aplikacja] → Wyczyść pamięć**. Aplikacja jest resetowana do stanu fabrycznego: wszystkie pliki, bazy danych, SharedPreferences i pamięć podręczna są usuwane. Aplikacja nie jest odinstalowywana; pozostaje zainstalowana bez danych użytkownika.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| packageName | string | ✓ | Nazwa pakietu aplikacji do wyczyszczenia, np. `com.example.myapp` |
| serial | string | | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Uwagi

- Ta operacja jest nieodwracalna — wszystkie dane aplikacji zostaną trwale usunięte.
- Aplikacja nie zostanie zatrzymana przed czyszczeniem; Android obsługuje to automatycznie.

## Przykłady

```json
{ "packageName": "com.example.myapp" }
```
