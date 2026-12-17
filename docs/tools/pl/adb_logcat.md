# adb_logcat

Wyświetl surowe logi z podłączonego urządzenia Android.

## Opis

Pobiera ostatnie wyjście logcat, opcjonalnie filtrowane według poziomu logu, nazwy pakietu lub specyfikacji filtra logcat. Gdy podano `packageName`, a `strict` jest `true`, zwracane są tylko logi z PID tej aplikacji.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| count | number |  | Liczba ostatnich wierszy logów do pobrania |
| filter | string |  | Specyfikacja filtra logcat, np. `*:E` dla samych błędów, `MyTag:D *:S` dla konkretnego tagu |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady filtrów

| Filtr | Znaczenie |
|-------|-----------|
| `*:E` | Tylko poziom błędu i wyższy z dowolnego tagu |
| `MyTag:D *:S` | Debug z `MyTag`, wycisz wszystko inne |
| `ActivityManager:I *:S` | Tylko Info z ActivityManager |

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "count": 100,
  "filter": "*:E"
}
```
<!-- TOOL_EXAMPLES_END -->
