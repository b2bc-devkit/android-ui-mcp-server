# adb_get_memory_usage

Pobierz statystyki użycia pamięci dla aplikacji Android.

## Opis

Zwraca podział PSS (Proportional Set Size) obejmujący stertę natywną, stertę Dalvik, grafikę, stos oraz całkowitą pamięć. Wszystkie wartości są w kilobajtach.

Wykorzystuje `adb shell dumpsys meminfo <packageName>` pod spodem.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| packageName | string | ✓ | Nazwa pakietu aplikacji, np. `com.example.myapp` |
| serial | string | | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Przykłady

```json
{ "packageName": "com.example.myapp" }
```
