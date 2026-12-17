# ui_wait_for_activity

Czekaj, aż określona aktywność Android stanie się aktywnością na pierwszym planie.

## Opis

Sprawdza aktywność na pierwszym planie w regularnych odstępach czasu, aż dopasuje się do oczekiwanej nazwy aktywności lub zostanie osiągnięty limit czasu. Przydatne do oczekiwania po zdarzeniu nawigacji przed interakcją z nowym ekranem.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| activity | string | ✓ | — | Nazwa aktywności, na którą czekać, np. `com.example.app/.MainActivity` lub po prostu `.MainActivity` |
| timeout | number | | 10000 | Maksymalny czas oczekiwania w milisekundach |
| interval | number | | 500 | Interwał sprawdzania w milisekundach |
| serial | string | | — | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{
  "activity": "com.example.app/.DashboardActivity",
  "timeout": 15000
}
```
