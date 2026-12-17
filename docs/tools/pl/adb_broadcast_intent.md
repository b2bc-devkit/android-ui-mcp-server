# adb_broadcast_intent

Wyślij Android broadcast intent przez `adb shell am broadcast`.

## Opis

Wysyła broadcast intent do aplikacji lub całego systemu. Przydatne do wyzwalania zdarzeń systemowych, testowania odbiorników broadcast lub wywoływania ukrytej funkcjonalności udostępnionej przez intenty.

Obsługuje dodatki typu string, integer, boolean i float.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| action | string | ✓ | — | Akcja intentu, np. `android.intent.action.BOOT_COMPLETED` |
| packageName | string | | — | Pakiet docelowy do ograniczenia broadcast |
| component | string | | — | Jawny komponent, np. `com.example.app/.MyReceiver` |
| extras | object | | — | Dodatki klucz-wartość (stringi, liczby, wartości logiczne) |
| serial | string | | — | Numer seryjny urządzenia docelowego, gdy podłączonych jest wiele urządzeń |

## Przykłady

```json
{
  "action": "com.example.app.MY_ACTION",
  "packageName": "com.example.app"
}
```

```json
{
  "action": "android.intent.action.BOOT_COMPLETED",
  "extras": { "fromUser": true }
}
```
