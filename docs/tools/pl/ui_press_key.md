# ui_press_key

Wyślij zdarzenie klawisza do urządzenia Android.

## Opis

Wysyła zdarzenie `KEYCODE_*` przez `adb shell input keyevent`. Obsługuje nazwane klawisze (np. `home`, `back`, `enter`, `volume_up`) oraz bezpośrednie numeryczne kody klawiszy.

### Typowe nazwy klawiszy

| Klawisz | Opis |
|---------|------|
| `home` | Przycisk Home (KEYCODE_HOME) |
| `back` | Przycisk Back (KEYCODE_BACK) |
| `enter` | Klawisz Enter |
| `space` | Spacja |
| `delete` / `backspace` | Delete/backspace |
| `volume_up` / `volume_down` | Klawisze głośności |
| `power` | Przycisk zasilania |
| `dpad_up/down/left/right` | Nawigacja D-pad |
| `copy` / `paste` / `cut` | Skróty schowka |
| `screenshot` | Klawisz zrzutu ekranu |
| `app_switch` | Klawisz ostatnich aplikacji |
| `escape` | Klawisz Escape |

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| keycode | string | ✓ | Nazwa klawisza (patrz tabela) lub numeryczny kod klawisza Android |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
