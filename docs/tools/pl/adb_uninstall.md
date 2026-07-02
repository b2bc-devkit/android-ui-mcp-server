# adb_uninstall

Odinstaluj aplikację z podłączonego urządzenia Android.

## Opis

Usuwa określoną aplikację z urządzenia używając `adb uninstall`. Opcjonalnie zachowuje katalogi danych i pamięci podręcznej aplikacji po odinstalowaniu.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| packageName | string | ✓ | — | Nazwa pakietu aplikacji do odinstalowania, np. `com.example.app` |
| keepData | boolean | | false | Zachowaj katalogi danych i pamięci podręcznej aplikacji po odinstalowaniu |
| serial | string | | — | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Przykłady

```json
{ "packageName": "com.example.app" }
```

```json
{ "packageName": "com.example.app", "keepData": true }
```
