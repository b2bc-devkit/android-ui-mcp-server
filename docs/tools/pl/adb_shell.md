# adb_shell

Wykonaj polecenie powłoki na podłączonym urządzeniu Android.

## Opis

Uruchamia dowolne polecenie powłoki przez `adb shell` i zwraca jego wyjście. Może być używane do odpytywania stanu urządzenia, zarządzania pakietami, sprawdzania systemu plików i więcej.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| command | string | ✓ | Polecenie powłoki do wykonania |
| serial | string | | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

## Typowe polecenia

| Polecenie | Opis |
|-----------|------|
| `pm list packages` | Wyświetl wszystkie zainstalowane pakiety |
| `pm list packages -3` | Wyświetl tylko pakiety firm trzecich |
| `dumpsys battery` | Stan baterii |
| `getprop ro.build.version.release` | Wersja Android |
| `settings get global airplane_mode_on` | Pobierz ustawienie globalne |
| `input keyevent 26` | Naciśnij przycisk zasilania |

## Przykłady

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
