# adb_broadcast_intent

Wyślij Android broadcast intent przez `adb shell am broadcast`.

## Opis

Wysyła broadcast intent do aplikacji lub całego systemu. Przydatne do wyzwalania zdarzeń systemowych, testowania odbiorników broadcast lub wywoływania ukrytej funkcjonalności udostępnionej przez intenty.

Obsługuje dodatki typu string, integer, boolean i float.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| action | string | ✓ | Akcja intentu, np. `android.intent.action.BOOT_COMPLETED` |
| extra | string |  | Opcjonalny dodatek tekstowy w formie 'key=value' (przekazywany przez --es) |
| serial | string |  | Numer seryjny urządzenia docelowego, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "action": "com.example.myapp.MY_ACTION"
}
```
<!-- TOOL_EXAMPLES_END -->
