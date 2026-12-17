# diag_logs

Odczytaj wewnętrzne logi diagnostyczne serwera MCP — ten sam strumień, który jest widoczny w panelu Diagnostyka w interfejsie administracyjnym.

## Opis

Zwraca ostatnie wiersze z wewnętrznego bufora pierścieniowego logów serwera (zachowywane jest maksymalnie 1000 wierszy). To własne wyjście runtime serwera: parowanie bezprzewodowe i wykrywanie mDNS, kondycja serwera adb i jego restarty, cykl życia podglądu na żywo scrcpy i UIAutomator2, śledzenie emulatorów, połączenia klientów MCP i śledzenie wywołań narzędzi.

Użyj tego narzędzia do diagnozowania samego serwera — dlaczego parowanie się nie powiodło, czy urządzenie zostało wykryte, co stało się podczas wywołania narzędzia. Do logów **z urządzenia Android** użyj zamiast tego `adb_logcat` lub `adb_app_logs`.

Każdy wiersz jest samoopisujący w formacie `[<znacznik czasu rfc3339>] [<POZIOM>] <wiadomość>`, gdzie tekst wiadomości zwykle zaczyna się od tagu komponentu w nawiasach, np. `[ADB]`, `[DAEMON]`, `[SCRCPY]`, `[UIA2]`, `[EMULATOR]`, `[NET]` lub `[MCP]`. Kilka wierszy statusu (postęp kreatora, echo terminala) nie ma prefiksu czasu/poziomu i jest traktowanych jako poziom `info` z komponentem `other`.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| component | string |  | Filtr kanonicznego tagu komponentu (małe litery, np. `adb`, `daemon`, `scrcpy`, `uia2`, `emulator`, `net`, `diagnostics`; użyj `other` dla wierszy bez tagu) |
| count | number |  | Liczba najnowszych pasujących wierszy do zwrócenia (maks. 1000) |
| level | string |  | Minimalny poziom: `trace`, `debug`, `info`, `warn` lub `error`. `warn` zwraca ostrzeżenia i błędy; `error` zwraca tylko błędy |
| search | string |  | Filtr podciągu bez rozróżniania wielkości liter na surowym wierszu (np. numer seryjny urządzenia, endpoint IP, `track-devices`) |
<!-- TOOL_PARAMETERS_END -->

## Pola wyniku

| Pole | Opis |
|-------|-------------|
| lines | Pasujące wiersze logów, od najstarszych |
| count | Liczba zwróconych wierszy |
| matched | Łączna liczba wierszy pasujących do filtrów przed obcięciem do `count` |
| bufferLines | Łączna liczba wierszy aktualnie zachowanych w buforze serwera |
| components | Posortowana lista tagów komponentów obecnych w buforze — pomoc przy odkrywaniu wartości filtra `component` |

## Przykłady

```json
{ "count": 200, "level": "warn" }
```

```json
{ "component": "adb", "level": "error", "count": 50 }
```

```json
{ "search": "emulator-5554", "count": 100 }
```
