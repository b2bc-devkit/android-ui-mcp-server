# ADB WiFi Configuration

## Introduction

Android MCP Server supports connections to Android devices over WiFi, enabling wireless automation and testing without the need for a USB cable.

## Configuration methods

### 1. Via Visual Studio Code Settings (Recommended)

This is the simplest configuration method, using the VS Code UI.

**Steps:**
1. Open VS Code Settings (⌘+, on macOS or Ctrl+, on Windows/Linux)
2. Search for: "Android MCP Server"
3. Set the fields: Pairing IP, Pairing Port, Pairing Code, Connect IP, Connect Port
4. Enter the values from the Wireless Debugging screen on your device
5. Save settings
6. Restart the MCP server

**VS Code settings UI:**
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

### 2. Via environment variables

Add pairing/connection environment variables in your MCP server configuration.

**In the MCP config file (`settings.json`):**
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

### 3. Manual connection via tools

You can manually connect and disconnect devices using dedicated MCP tools.

**Connect:**
```json
{
  "name": "adb_wifi_connect",
  "arguments": {
    "ipAddress": "192.168.1.100:5555"
  }
}
```

**Disconnect:**
```json
{
  "name": "adb_wifi_disconnect",
  "arguments": {
    "ipAddress": "192.168.1.100:5555"
  }
}
```

or disconnect the current device:
```json
{
  "name": "adb_wifi_disconnect",
  "arguments": {}
}
```

### 4. Forced startup setup in browser (QR + 5 text fields)

You can launch the server so that it **always** shows the setup screen in the browser, even if you already have WiFi values set in env.

**CLI flags:**

```bash
android-mcp-server --force-wifi-prompt
```

or:

```bash
android-mcp-server --wifi-setup
```

**Environment variable:**

```bash
ADB_WIFI_FORCE_PROMPT=true android-mcp-server
```

On startup, a single setup window opens with two options:

1. **QR pairing** (scan the QR code from the Wireless Debugging section)
2. **Manual entry** in 5 text fields below the QR:
  - `Pairing IP`
  - `Pairing Port`
  - `Pairing Code`
  - `Connect IP`
  - `Connect Port`

After clicking the "Use manual values" button, the server takes the entered data and proceeds to `adb pair`/`adb connect`.

If you choose QR and scan the code, pairing is performed automatically.

In non-interactive environments (e.g. CI) you can disable the prompt:

```bash
ADB_WIFI_STARTUP_PROMPT=0 android-mcp-server
```

You can also provide everything via env without a prompt:

```bash
ADB_WIFI_PAIRING_IP=192.168.1.17 \
ADB_WIFI_PAIRING_PORT=39483 \
ADB_WIFI_PAIRING_CODE=466476 \
ADB_WIFI_CONNECT_IP=192.168.1.17 \
ADB_WIFI_CONNECT_PORT=41103 \
android-mcp-server
```

## Preparing the Android device

To enable ADB over WiFi on an Android device:

### Method 1: Via USB (traditional)
1. Connect the device via USB
2. Make sure USB debugging is enabled
3. Open a terminal and run:
   ```bash
   adb tcpip 5555
   ```
4. Find the device IP address:
   - Settings → About phone → Status → IP address
   - or run: `adb shell ip addr show wlan0`
5. Disconnect the USB cable
6. Connect using the IP address:
   ```bash
   adb connect 192.168.1.100:5555
   ```

### Method 2: Via developer settings (Android 11+)
1. Enable Developer options
2. Enable "Wireless debugging"
3. Tap "Pair device with pairing code"
4. Use the code and port shown on the screen:
   ```bash
   adb pair <IP>:<PORT>
   <PAIRING_CODE>
   ```
5. After pairing, connect using the main IP address and port from the "Wireless debugging" screen

## IP address format

The IP address can be provided in the following formats:

✅ **Valid:**
- `192.168.1.100:5555` (with port)
- `192.168.1.100` (without port, default port 5555 is used)
- `10.0.0.50:5555`

❌ **Invalid:**
- `192.168.1.100:` (port is empty)
- `192.168.1.` (incomplete IP address)
- `localhost:5555` (use an IP address, not a hostname)

## Troubleshooting

### Cannot connect to device

**Problem:** `failed to connect to <IP>:5555`

**Solutions:**
1. Check that the device and computer are on the same WiFi network
2. Make sure you ran `adb tcpip 5555` via USB
3. Check that the firewall is not blocking the connection
4. Restart the ADB server: `adb kill-server && adb start-server`

### Connection drops

**Problem:** Device disconnects after some time

**Solutions:**
1. Disable battery optimization for ADB
2. In developer settings, set "Stay awake"
3. Make sure WiFi doesn't turn off during sleep
4. Reconnect using `adb_wifi_connect`

### Multiple devices connected

**Problem:** `more than one device/emulator`

**Solution:**
1. List devices: `adb devices`
2. Disconnect unneeded devices using `adb_wifi_disconnect`
3. Or specify a particular device in the configuration

## Advantages of ADB WiFi

✅ **Convenience:** No cables
✅ **Mobility:** Freedom to move the device during tests
✅ **Automation:** Easy CI/CD integration
✅ **Multiple devices:** Easy switching between devices

## Limitations

⚠️ **Performance:** May be slower than USB
⚠️ **Stability:** Connection can drop if WiFi is unstable
⚠️ **Security:** Ensure your WiFi network is secure
⚠️ **Compatibility:** Not all devices support wireless debugging

## See also

- [Polska wersja](WIFI_CONFIGURATION.pl.md)
