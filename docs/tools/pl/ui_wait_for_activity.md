# ui_wait_for_activity

Czekaj, aż określona aktywność Android stanie się aktywnością na pierwszym planie.

## Opis

Sprawdza aktywność na pierwszym planie w regularnych odstępach czasu, aż dopasuje się do oczekiwanej nazwy aktywności lub zostanie osiągnięty limit czasu. Przydatne do oczekiwania po zdarzeniu nawigacji przed interakcją z nowym ekranem.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| activity | string | ✓ | Nazwa aktywności, na którą czekać, np. `com.example.app/.MainActivity` lub po prostu `.MainActivity` |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| timeoutMs | number |  | Maksymalny czas oczekiwania w milisekundach |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "activity": "com.example.myapp/.MainActivity"
}
```
<!-- TOOL_EXAMPLES_END -->
