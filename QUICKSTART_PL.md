# 🚀 Szybki Start - ADB WiFi

## Włączanie ADB przez WiFi na telefonie

### Metoda 1: Android 11 i nowsze (NAJŁATWIEJSZA)

1. **Włącz opcje dewelopera:**
   - Ustawienia → O telefonie
   - Kliknij 7 razy w "Numer kompilacji"

2. **Włącz debugowanie bezprzewodowe:**
   - Ustawienia → System → Opcje dewelopera
   - Włącz "Debugowanie bezprzewodowe" (Wireless debugging)

3. **Sparuj urządzenie:**
   - Kliknij "Parowanie urządzenia kodem parowania"
   - Telefon wyświetli kod i adres IP
   - W terminalu wykonaj:
     ```bash
     adb pair <IP>:<PORT>
     ```
   - Wpisz kod z telefonu

4. **Zapisz adres IP:**
   - W ekranie "Debugowanie bezprzewodowe" znajdź adres IP
   - Format: `192.168.1.100:5555` (twój IP może się różnić)

### Metoda 2: Wszystkie wersje (przez USB)

1. **Podłącz telefon przez USB**

2. **Włącz tryb WiFi:**
   ```bash
   adb tcpip 5555
   ```

3. **Znajdź adres IP telefonu:**
   - Opcja A: W ustawieniach telefonu
     - Ustawienia → O telefonie → Status → Adres IP
   - Opcja B: Przez ADB
     ```bash
     adb shell ip addr show wlan0 | grep "inet "
     ```

4. **Odłącz USB i połącz przez WiFi:**
   ```bash
   adb connect 192.168.1.100:5555
   ```

5. **Sprawdź połączenie:**
   ```bash
   adb devices
   ```
   Powinieneś zobaczyć: `192.168.1.100:5555    device`

---

## Konfiguracja w VS Code

### Krok 1: Otwórz ustawienia
- macOS: `⌘ + ,`
- Windows/Linux: `Ctrl + ,`

### Krok 2: Wyszukaj konfigurację
Wpisz w wyszukiwarce: **"Android MCP Server"**

### Krok 3: Wprowadź adres IP
W polu **"Adb Wifi Ip Address"** wpisz adres IP telefonu, np.:
```
192.168.1.100:5555
```

### Krok 4: Zapisz i zrestartuj
- Zapisz ustawienia
- Zrestartuj MCP server

---

## Weryfikacja połączenia

Po uruchomieniu servera sprawdź logi. Powinieneś zobaczyć:

```
[INFO] ADB verified
[INFO] Attempting to connect to device via WiFi: 192.168.1.100:5555
[INFO] WiFi connection established: connected to 192.168.1.100:5555
```

Jeśli coś poszło nie tak:
```
[WARN] WiFi connection failed: cannot connect to 192.168.1.100:5555
[INFO] Falling back to USB connection...
```

---

## Najczęstsze problemy

### ❌ "cannot connect to IP:5555"

**Rozwiązanie:**
1. Sprawdź, czy telefon i komputer są w tej samej sieci WiFi
2. Upewnij się, że wykonałeś `adb tcpip 5555`
3. Sprawdź, czy adres IP jest poprawny
4. Zrestartuj ADB:
   ```bash
   adb kill-server
   adb start-server
   ```

### ❌ Połączenie się przerywa

**Rozwiązanie:**
1. W ustawieniach dewelopera włącz "Pozostań aktywny podczas ładowania"
2. Wyłącz oszczędzanie energii dla WiFi
3. Połącz się ponownie używając VS Code settings

### ❌ "more than one device"

**Rozwiązanie:**
1. Rozłącz inne urządzenia:
   ```bash
   adb devices  # zobacz listę
   adb disconnect <IP>  # rozłącz niepotrzebne
   ```

---

## Szybkie polecenia

```bash
# Włącz tryb WiFi
adb tcpip 5555

# Połącz się
adb connect 192.168.1.100:5555

# Rozłącz się
adb disconnect 192.168.1.100:5555

# Zobacz urządzenia
adb devices

# Zrestartuj ADB
adb kill-server && adb start-server

# Znajdź IP telefonu
adb shell ip addr show wlan0 | grep "inet "
```

---

## Porady

💡 **Tip 1:** Zapisz adres IP w notatniku - zazwyczaj się nie zmienia

💡 **Tip 2:** W domowej sieci WiFi IP może być stałe

💡 **Tip 3:** Możesz mieć jednocześnie USB i WiFi - użyj `adb devices -l` aby wybrać konkretne urządzenie

💡 **Tip 4:** Domyślny port to 5555, ale możesz użyć innego (np. 5556)

---

## Gotowe!

Teraz możesz używać Android MCP Server bez kabli! 🎉

W razie problemów zajrzyj do [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) po szczegółową pomoc.
