# adb_logcat

Wyświetl surowe logi z podłączonego urządzenia Android.

## Opis

Pobiera ostatnie wyjście logcat, opcjonalnie filtrowane według poziomu logu, nazwy pakietu lub specyfikacji filtra logcat. Gdy podano `packageName`, a `strict` jest `true`, zwracane są tylko logi z PID tej aplikacji.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| lines | number | | 100 | Liczba ostatnich wierszy logów do pobrania |
| filter | string | | — | Specyfikacja filtra logcat, np. `*:E` dla samych błędów, `MyTag:D *:S` dla konkretnego tagu |
| packageName | string | | — | Filtruj logi dla konkretnego pakietu aplikacji |
| strict | boolean | | false | Gdy `true` i ustawiono `packageName`, filtruj wyłącznie po PID aplikacji |
| serial | string | | — | Opcjonalny numer seryjny urządzenia |

## Przykłady filtrów

| Filtr | Znaczenie |
|-------|-----------|
| `*:E` | Tylko poziom błędu i wyższy z dowolnego tagu |
| `MyTag:D *:S` | Debug z `MyTag`, wycisz wszystko inne |
| `ActivityManager:I *:S` | Tylko Info z ActivityManager |

## Przykłady

```json
{ "lines": 200, "filter": "*:E" }
```

```json
{
  "packageName": "com.example.app",
  "strict": true,
  "lines": 500
}
```
