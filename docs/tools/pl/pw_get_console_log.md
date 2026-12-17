# pw_get_console_log

Pobierz wpisy logów konsoli przechwycone z połączonego WebView.

## Opis

Zwraca wpisy logów konsoli przechwycone z połączonego WebView od ostatniego połączenia lub wyczyszczenia bufora. Wpisy zawierają poziom logu, komunikat, znacznik czasu i lokalizację źródłową, gdy jest dostępna.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Przechwytywanie logów rozpoczyna się po nawiązaniu połączenia WebView
- Użyj `pw_clear_console_log`, aby zresetować bufor
- Bufor jest automatycznie czyszczony przy rozłączeniu

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
