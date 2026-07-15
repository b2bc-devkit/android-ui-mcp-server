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
        "icon": "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiB2aWV3Qm94PSIwIDAgNTEyIDUxMiIgcm9sZT0iaW1nIiBhcmlhLWxhYmVsPSJBbmRyb2lkIFVJIE1DUCBTZXJ2ZXIiPgogIDxyZWN0IHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiByeD0iOTYiIGZpbGw9IiMwRjE3MkEiLz4KICA8cmVjdCB4PSI5NiIgeT0iMTQwIiB3aWR0aD0iMzIwIiBoZWlnaHQ9IjI1MiIgcng9IjY0IiBmaWxsPSIjMjJDNTVFIi8+CiAgPHJlY3QgeD0iMTM2IiB5PSIxODAiIHdpZHRoPSIyNDAiIGhlaWdodD0iMTcyIiByeD0iNDgiIGZpbGw9IiMwQjEyMjAiLz4KICA8Y2lyY2xlIGN4PSIxOTYiIGN5PSIyMzYiIHI9IjE4IiBmaWxsPSIjMjJDNTVFIi8+CiAgPGNpcmNsZSBjeD0iMzE2IiBjeT0iMjM2IiByPSIxOCIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjIxNiIgeT0iMjgwIiB3aWR0aD0iODAiIGhlaWdodD0iMjQiIHJ4PSIxMiIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjE1NiIgeT0iMTA4IiB3aWR0aD0iNTYiIGhlaWdodD0iMjgiIHJ4PSIxNCIgZmlsbD0iIzIyQzU1RSIgdHJhbnNmb3JtPSJyb3RhdGUoLTMwIDE1NiAxMDgpIi8+CiAgPHJlY3QgeD0iMzAwIiB5PSIxMDgiIHdpZHRoPSI1NiIgaGVpZ2h0PSIyOCIgcng9IjE0IiBmaWxsPSIjMjJDNTVFIiB0cmFuc2Zvcm09InJvdGF0ZSgzMCAzMDAgMTA4KSIvPgo8L3N2Zz4K",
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

W środowiskach nieinteraktywnych (np. CI) możesz wyłączyć prompt:

```bash
ADB_WIFI_STARTUP_PROMPT=0 android-mcp-server
```

Możesz też podać wszystko przez env bez promptu:

```bash
ADB_WIFI_PAIRING_IP=192.168.1.17 \
ADB_WIFI_PAIRING_PORT=39483 \
ADB_WIFI_PAIRING_CODE=466476 \
ADB_WIFI_CONNECT_IP=192.168.1.17 \
ADB_WIFI_CONNECT_PORT=41103 \
android-mcp-server
```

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

