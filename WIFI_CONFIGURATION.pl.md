# Konfiguracja ADB WiFi

## Wprowadzenie

Android MCP Server obsługuje połączenia z urządzeniami Android poprzez WiFi, co pozwala na bezprzewodową automatyzację i testowanie bez konieczności podłączania urządzenia przez USB.

## Metody konfiguracji

### 1. Konfiguracja przez Visual Studio Code Settings (Zalecane)

To jest najprostszy sposób konfiguracji, który wykorzystuje interfejs użytkownika VS Code.

**Kroki:**
1. Otwórz VS Code Settings (⌘+, na macOS lub Ctrl+, na Windows/Linux)
2. Wpisz w wyszukiwarce: "Android MCP Server"
3. Ustaw pola: Pairing IP, Pairing Port, Pairing Code, Connect IP, Connect Port
4. Wprowadź wartości z ekranu Wireless Debugging na urządzeniu
5. Zapisz ustawienia
6. Zrestartuj MCP server

**Interfejs ustawień VS Code:**
```
┌─────────────────────────────────────────────────┐
│ Android MCP Server                              │
├─────────────────────────────────────────────────┤
│ Pairing IP / Pairing Port / Pairing Code       │
│ Connect IP / Connect Port                       │
│ ┌─────────────────────────────────────────────┐ │
│ │ Pairing IP: 192.168.1.17                    │ │
│ │ Pairing Port: 39483                          │ │
│ │ Pairing Code: 466476                         │ │
│ │ Connect IP: 192.168.1.17                     │ │
│ │ Connect Port: 41103                          │ │
│ └─────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────┘
```

### 2. Konfiguracja przez zmienną środowiskową

Dodaj zmienne środowiskowe parowania/połączenia w konfiguracji MCP server.

**W pliku konfiguracyjnym MCP (`settings.json`):**
```json
{
  "mcp": {
    "servers": {
      "Android UI MCP Server": {
        "type": "stdio",
        "icon": "data:image/png;base64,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",
        "command": "android-mcp-server",
        "args": [],
        "env": {
          "ANDROID_HOME": "/path/to/android-sdk",
          "PATH": "${env:PATH}:/path/to/android-sdk/platform-tools",
          "ADB_WIFI_PAIRING_IP": "192.168.1.17",
          "ADB_WIFI_PAIRING_PORT": "39483",
          "ADB_WIFI_PAIRING_CODE": "466476",
          "ADB_WIFI_CONNECT_IP": "192.168.1.17",
          "ADB_WIFI_CONNECT_PORT": "41103"
        }
      }
    }
  }
}
```

### 3. Ręczne połączenie przez narzędzie

Możesz ręcznie łączyć i rozłączać urządzenia używając dedykowanych narzędzi MCP.

**Połączenie:**
```json
{
  "name": "adb_wifi_connect",
  "arguments": {
    "ipAddress": "192.168.1.100:5555"
  }
}
```

**Rozłączenie:**
```json
{
  "name": "adb_wifi_disconnect",
  "arguments": {
    "ipAddress": "192.168.1.100:5555"
  }
}
```

lub rozłącz aktualne urządzenie:
```json
{
  "name": "adb_wifi_disconnect",
  "arguments": {}
}
```

### 4. Wymuszony startup setup w przeglądarce (QR + 5 pól tekstowych)

Od teraz możesz uruchomić serwer tak, aby **zawsze** pokazał ekran setupu w przeglądarce,
nawet jeśli masz już ustawione wartości WiFi w env.

**Flagi CLI:**

```bash
android-mcp-server --force-wifi-prompt
```

lub:

```bash
android-mcp-server --wifi-setup
```

**Zmienna środowiskowa:**

```bash
ADB_WIFI_FORCE_PROMPT=true android-mcp-server
```

Po starcie otwiera się jedno okno setupu, w którym użytkownik ma od razu dwie opcje:

1. **QR pairing** (skan kodu QR z sekcji Wireless Debugging)
2. **Ręczne wpisanie danych** w 5 polach tekstowych pod QR:
  - `Pairing IP`
  - `Pairing Port`
  - `Pairing Code`
  - `Connect IP`
  - `Connect Port`

Po kliknięciu przycisku „Użyj ręcznych wartości” serwer pobiera wpisane dane i przechodzi do `adb pair`/`adb connect`.

Jeśli wybierzesz QR i zeskanujesz kod, parowanie wykona się automatycznie.

> **Uwaga:** Konfiguracja WiFi odbywa się wyłącznie przez kreator w UI.
> Nie ma zmiennych środowiskowych do parowania WiFi — backend Rust
> obsługuje parowanie przez endpointy HTTP (`/wizard/pair-manual`, `/wizard/connect`).

## Przygotowanie urządzenia Android

Aby włączyć ADB przez WiFi na urządzeniu Android:

### Metoda 1: Przez USB (tradycyjna)
1. Podłącz urządzenie przez USB
2. Upewnij się, że USB debugging jest włączony
3. Otwórz terminal i wykonaj:
   ```bash
   adb tcpip 5555
   ```
4. Znajdź adres IP urządzenia:
   - Ustawienia → O telefonie → Status → Adres IP
   - lub wykonaj: `adb shell ip addr show wlan0`
5. Odłącz kabel USB
6. Połącz się używając adresu IP:
   ```bash
   adb connect 192.168.1.100:5555
   ```

### Metoda 2: Przez ustawienia dewelopera (Android 11+)
1. Włącz Opcje dewelopera
2. Włącz "Debugowanie bezprzewodowe" (Wireless debugging)
3. Kliknij "Parowanie urządzenia kodem parowania"
4. Użyj kodu i portu wyświetlonego na ekranie:
   ```bash
   adb pair <IP>:<PORT>
   <KOD_PAROWANIA>
   ```
5. Po parowaniu, połącz się używając głównego adresu IP i portu z ekranu "Debugowanie bezprzewodowe"

## Formatowanie adresu IP

Adres IP może być podany w następujących formatach:

✅ **Poprawne:**
- `192.168.1.100:5555` (z portem)
- `192.168.1.100` (bez portu, używany domyślny port 5555)
- `10.0.0.50:5555`

❌ **Niepoprawne:**
- `192.168.1.100:` (port jest pusty)
- `192.168.1.` (niepełny adres IP)
- `localhost:5555` (używaj adresu IP, nie hostname)

## Rozwiązywanie problemów

### Nie można połączyć się z urządzeniem

**Problem:** `failed to connect to <IP>:5555`

**Rozwiązania:**
1. Sprawdź, czy urządzenie i komputer są w tej samej sieci WiFi
2. Upewnij się, że wykonałeś `adb tcpip 5555` przez USB
3. Sprawdź, czy firewall nie blokuje połączenia
4. Zrestartuj ADB server: `adb kill-server && adb start-server`

### Połączenie się przerywa

**Problem:** Urządzenie rozłącza się po pewnym czasie

**Rozwiązania:**
1. Wyłącz oszczędzanie baterii dla ADB
2. W ustawieniach dewelopera ustaw "Pozostań aktywny" (Stay awake)
3. Upewnij się, że WiFi nie wyłącza się podczas uśpienia
4. Połącz ponownie używając `adb_wifi_connect`

### Wiele urządzeń podłączonych

**Problem:** `more than one device/emulator`

**Rozwiązanie:**
1. Wyświetl listę urządzeń: `adb devices`
2. Rozłącz niepotrzebne urządzenia używając `adb_wifi_disconnect`
3. Lub określ konkretne urządzenie w konfiguracji

## Zalety ADB WiFi

✅ **Wygoda:** Brak kabli
✅ **Mobilność:** Swobodne poruszanie urządzeniem podczas testów
✅ **Automatyzacja:** Łatwa integracja z CI/CD
✅ **Wiele urządzeń:** Łatwe przełączanie między urządzeniami

## Ograniczenia

⚠️ **Wydajność:** Może być wolniejsze niż USB
⚠️ **Stabilność:** Zależy od jakości połączenia WiFi
⚠️ **Bezpieczeństwo:** Wymaga tego samego WiFi dla bezpieczeństwa
⚠️ **Bateria:** Może szybciej rozładowywać baterię

## Przykłady użycia

### Automatyczne połączenie przy starcie

Ustaw zmienne WiFi (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) w konfiguracji MCP, a server automatycznie sparuje/połączy się z urządzeniem przy starcie.

### Przełączanie między USB a WiFi

Zostaw pola WiFi puste, aby używać USB. Ustaw wartości WiFi, aby używać połączenia bezprzewodowego.

### Testy w CI/CD

```json
{
  "env": {
    "ADB_WIFI_CONNECT_IP": "${DEVICE_IP_FROM_CI}",
    "ADB_WIFI_CONNECT_PORT": "${DEVICE_PORT_FROM_CI}"
  }
}
```

## Wsparcie

W razie problemów sprawdź logi MCP server lub uruchom:
```bash
adb devices -l
```
aby zobaczyć wszystkie podłączone urządzenia.

## Zobacz też

- [English version](WIFI_CONFIGURATION.md)

