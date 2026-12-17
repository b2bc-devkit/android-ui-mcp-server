# pw_get_console_log

Pobierz wpisy logów konsoli przechwycone z połączonego WebView.

## Opis

Zwraca wpisy logów konsoli przechwycone z połączonego WebView od ostatniego połączenia lub wyczyszczenia bufora. Wpisy zawierają poziom logu, komunikat, znacznik czasu i lokalizację źródłową, gdy jest dostępna.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| limit | number | | 100 | Maksymalna liczba wpisów do zwrócenia (najnowsze) |
| level | string | | — | Filtruj według poziomu logu (`log`, `info`, `warn`, `error`, `debug`). Zwraca wszystkie poziomy, jeśli pominięto |
| packageName | string | | — | Opcjonalna nazwa pakietu (zarezerwowane do przyszłego użytku) |

## Uwagi

- Przechwytywanie logów rozpoczyna się po nawiązaniu połączenia WebView
- Użyj `pw_clear_console_log`, aby zresetować bufor
- Bufor jest automatycznie czyszczony przy rozłączeniu

## Przykłady

```json
{ "limit": 50 }
```

```json
{ "level": "error", "limit": 20 }
```
