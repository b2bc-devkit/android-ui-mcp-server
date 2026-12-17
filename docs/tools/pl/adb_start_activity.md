# adb_start_activity

Uruchom Android Activity przez `adb shell am start`.

## Opis

Uruchamia activity używając intentów jawnych (komponent) lub niejawnych (akcja/dane). Obsługuje dodatki intentu (string, integer, boolean), flagi intentu oraz oczekiwanie na pełne uruchomienie activity.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| packageName | string | (lub action) | Nazwa pakietu aplikacji, np. `com.example.myapp`. Wymagane, chyba że ustawiono `action`. |
| activity | string | | Nazwa klasy activity, np. `.MainActivity` lub `com.example.app.MainActivity`. Łączone z `packageName` w celu utworzenia komponentu. |
| action | string | | Akcja intentu, np. `android.intent.action.VIEW`. Użyj samodzielnie lub razem z `packageName`/`activity`. |
| data | string | | URI danych intentu, np. `https://example.com` lub `package:com.example.app`. |
| extras | object | | Pary klucz-wartość przekazywane jako dodatki typu string. Liczby są przekazywane jako `--ei`, wartości logiczne jako `--ez`. |
| flags | string | | Flagi intentu w formacie hex, np. `0x10000000` (FLAG_ACTIVITY_NEW_TASK). |
| waitForLaunch | boolean | | Jeśli `true`, dodaje flagę `-W`, aby polecenie czekało na pełne uruchomienie activity. |
| serial | string | | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń. |

## Przykłady

Otwórz konkretne activity:
```json
{
  "packageName": "com.example.app",
  "activity": ".MainActivity"
}
```

Otwórz URL:
```json
{
  "action": "android.intent.action.VIEW",
  "data": "https://example.com"
}
```

Otwórz ustawienia aplikacji:
```json
{
  "action": "android.settings.APPLICATION_DETAILS_SETTINGS",
  "data": "package:com.example.app"
}
```

Przekaż dodatki:
```json
{
  "packageName": "com.example.app",
  "activity": ".DeepLinkActivity",
  "extras": { "userId": "123", "debugMode": true }
}
```
