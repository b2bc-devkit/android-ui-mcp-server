# Przykłady konfiguracji MCP dla Android MCP Server

## Podstawowa konfiguracja (USB)

```json
{
  "mcpServers": {
    "Android UI MCP Server": {
      "command": "node",
      "icon": "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiB2aWV3Qm94PSIwIDAgNTEyIDUxMiIgcm9sZT0iaW1nIiBhcmlhLWxhYmVsPSJBbmRyb2lkIFVJIE1DUCBTZXJ2ZXIiPgogIDxyZWN0IHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiByeD0iOTYiIGZpbGw9IiMwRjE3MkEiLz4KICA8cmVjdCB4PSI5NiIgeT0iMTQwIiB3aWR0aD0iMzIwIiBoZWlnaHQ9IjI1MiIgcng9IjY0IiBmaWxsPSIjMjJDNTVFIi8+CiAgPHJlY3QgeD0iMTM2IiB5PSIxODAiIHdpZHRoPSIyNDAiIGhlaWdodD0iMTcyIiByeD0iNDgiIGZpbGw9IiMwQjEyMjAiLz4KICA8Y2lyY2xlIGN4PSIxOTYiIGN5PSIyMzYiIHI9IjE4IiBmaWxsPSIjMjJDNTVFIi8+CiAgPGNpcmNsZSBjeD0iMzE2IiBjeT0iMjM2IiByPSIxOCIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjIxNiIgeT0iMjgwIiB3aWR0aD0iODAiIGhlaWdodD0iMjQiIHJ4PSIxMiIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjE1NiIgeT0iMTA4IiB3aWR0aD0iNTYiIGhlaWdodD0iMjgiIHJ4PSIxNCIgZmlsbD0iIzIyQzU1RSIgdHJhbnNmb3JtPSJyb3RhdGUoLTMwIDE1NiAxMDgpIi8+CiAgPHJlY3QgeD0iMzAwIiB5PSIxMDgiIHdpZHRoPSI1NiIgaGVpZ2h0PSIyOCIgcng9IjE0IiBmaWxsPSIjMjJDNTVFIiB0cmFuc2Zvcm09InJvdGF0ZSgzMCAzMDAgMTA4KSIvPgo8L3N2Zz4K",
      "args": [
        "/Users/admin/Projects/android-ui-mcp-server/dist/index.js"
      ],
      "env": {
        "ANDROID_HOME": "/Users/admin/Library/Android/sdk",
        "PATH": "/usr/local/bin:/usr/bin:/bin:/Users/admin/Library/Android/sdk/platform-tools"
      }
    }
  }
}
```

## Konfiguracja z ADB WiFi (automatyczne połączenie)

```json
{
  "mcpServers": {
    "Android UI MCP Server": {
      "command": "node",
      "icon": "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiB2aWV3Qm94PSIwIDAgNTEyIDUxMiIgcm9sZT0iaW1nIiBhcmlhLWxhYmVsPSJBbmRyb2lkIFVJIE1DUCBTZXJ2ZXIiPgogIDxyZWN0IHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiByeD0iOTYiIGZpbGw9IiMwRjE3MkEiLz4KICA8cmVjdCB4PSI5NiIgeT0iMTQwIiB3aWR0aD0iMzIwIiBoZWlnaHQ9IjI1MiIgcng9IjY0IiBmaWxsPSIjMjJDNTVFIi8+CiAgPHJlY3QgeD0iMTM2IiB5PSIxODAiIHdpZHRoPSIyNDAiIGhlaWdodD0iMTcyIiByeD0iNDgiIGZpbGw9IiMwQjEyMjAiLz4KICA8Y2lyY2xlIGN4PSIxOTYiIGN5PSIyMzYiIHI9IjE4IiBmaWxsPSIjMjJDNTVFIi8+CiAgPGNpcmNsZSBjeD0iMzE2IiBjeT0iMjM2IiByPSIxOCIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjIxNiIgeT0iMjgwIiB3aWR0aD0iODAiIGhlaWdodD0iMjQiIHJ4PSIxMiIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjE1NiIgeT0iMTA4IiB3aWR0aD0iNTYiIGhlaWdodD0iMjgiIHJ4PSIxNCIgZmlsbD0iIzIyQzU1RSIgdHJhbnNmb3JtPSJyb3RhdGUoLTMwIDE1NiAxMDgpIi8+CiAgPHJlY3QgeD0iMzAwIiB5PSIxMDgiIHdpZHRoPSI1NiIgaGVpZ2h0PSIyOCIgcng9IjE0IiBmaWxsPSIjMjJDNTVFIiB0cmFuc2Zvcm09InJvdGF0ZSgzMCAzMDAgMTA4KSIvPgo8L3N2Zz4K",
      "args": [
        "/Users/admin/Projects/android-ui-mcp-server/dist/index.js"
      ],
      "env": {
        "PATH": "/usr/local/bin:/usr/bin:/bin:/Users/admin/Library/Android/sdk/platform-tools",
        "ADB_WIFI_PAIRING_IP": "192.168.1.17",
        "ADB_WIFI_PAIRING_PORT": "39483",
        "ADB_WIFI_PAIRING_CODE": "466476",
        "ADB_WIFI_CONNECT_IP": "192.168.1.17",
        "ADB_WIFI_CONNECT_PORT": "41103"
      }
    }
  }
}
```

## Konfiguracja dla wielu urządzeń

### Device 1 - WiFi
```json
{
  "mcpServers": {
    "android-device-1": {
      "command": "node",
      "icon": "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiB2aWV3Qm94PSIwIDAgNTEyIDUxMiIgcm9sZT0iaW1nIiBhcmlhLWxhYmVsPSJBbmRyb2lkIFVJIE1DUCBTZXJ2ZXIiPgogIDxyZWN0IHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiByeD0iOTYiIGZpbGw9IiMwRjE3MkEiLz4KICA8cmVjdCB4PSI5NiIgeT0iMTQwIiB3aWR0aD0iMzIwIiBoZWlnaHQ9IjI1MiIgcng9IjY0IiBmaWxsPSIjMjJDNTVFIi8+CiAgPHJlY3QgeD0iMTM2IiB5PSIxODAiIHdpZHRoPSIyNDAiIGhlaWdodD0iMTcyIiByeD0iNDgiIGZpbGw9IiMwQjEyMjAiLz4KICA8Y2lyY2xlIGN4PSIxOTYiIGN5PSIyMzYiIHI9IjE4IiBmaWxsPSIjMjJDNTVFIi8+CiAgPGNpcmNsZSBjeD0iMzE2IiBjeT0iMjM2IiByPSIxOCIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjIxNiIgeT0iMjgwIiB3aWR0aD0iODAiIGhlaWdodD0iMjQiIHJ4PSIxMiIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjE1NiIgeT0iMTA4IiB3aWR0aD0iNTYiIGhlaWdodD0iMjgiIHJ4PSIxNCIgZmlsbD0iIzIyQzU1RSIgdHJhbnNmb3JtPSJyb3RhdGUoLTMwIDE1NiAxMDgpIi8+CiAgPHJlY3QgeD0iMzAwIiB5PSIxMDgiIHdpZHRoPSI1NiIgaGVpZ2h0PSIyOCIgcng9IjE0IiBmaWxsPSIjMjJDNTVFIiB0cmFuc2Zvcm09InJvdGF0ZSgzMCAzMDAgMTA4KSIvPgo8L3N2Zz4K",
      "args": [
        "/Users/admin/Projects/android-ui-mcp-server/dist/index.js"
      ],
      "env": {
        "PATH": "/usr/local/bin:/usr/bin:/bin:/Users/admin/Library/Android/sdk/platform-tools",
        "ADB_WIFI_CONNECT_IP": "192.168.1.100",
        "ADB_WIFI_CONNECT_PORT": "5555"
      }
    }
  }
}
```

### Device 2 - USB
```json
{
  "mcpServers": {
    "android-device-2": {
      "command": "node",
      "icon": "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiB2aWV3Qm94PSIwIDAgNTEyIDUxMiIgcm9sZT0iaW1nIiBhcmlhLWxhYmVsPSJBbmRyb2lkIFVJIE1DUCBTZXJ2ZXIiPgogIDxyZWN0IHdpZHRoPSI1MTIiIGhlaWdodD0iNTEyIiByeD0iOTYiIGZpbGw9IiMwRjE3MkEiLz4KICA8cmVjdCB4PSI5NiIgeT0iMTQwIiB3aWR0aD0iMzIwIiBoZWlnaHQ9IjI1MiIgcng9IjY0IiBmaWxsPSIjMjJDNTVFIi8+CiAgPHJlY3QgeD0iMTM2IiB5PSIxODAiIHdpZHRoPSIyNDAiIGhlaWdodD0iMTcyIiByeD0iNDgiIGZpbGw9IiMwQjEyMjAiLz4KICA8Y2lyY2xlIGN4PSIxOTYiIGN5PSIyMzYiIHI9IjE4IiBmaWxsPSIjMjJDNTVFIi8+CiAgPGNpcmNsZSBjeD0iMzE2IiBjeT0iMjM2IiByPSIxOCIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjIxNiIgeT0iMjgwIiB3aWR0aD0iODAiIGhlaWdodD0iMjQiIHJ4PSIxMiIgZmlsbD0iIzIyQzU1RSIvPgogIDxyZWN0IHg9IjE1NiIgeT0iMTA4IiB3aWR0aD0iNTYiIGhlaWdodD0iMjgiIHJ4PSIxNCIgZmlsbD0iIzIyQzU1RSIgdHJhbnNmb3JtPSJyb3RhdGUoLTMwIDE1NiAxMDgpIi8+CiAgPHJlY3QgeD0iMzAwIiB5PSIxMDgiIHdpZHRoPSI1NiIgaGVpZ2h0PSIyOCIgcng9IjE0IiBmaWxsPSIjMjJDNTVFIiB0cmFuc2Zvcm09InJvdGF0ZSgzMCAzMDAgMTA4KSIvPgo8L3N2Zz4K",
      "args": [
        "/Users/admin/Projects/android-ui-mcp-server/dist/index.js"
      ],
      "env": {
        "ANDROID_HOME": "/Users/admin/Library/Android/sdk",
        "PATH": "/usr/local/bin:/usr/bin:/bin:/Users/admin/Library/Android/sdk/platform-tools"
      }
    }
  }
}
```

## Konfiguracja dla VS Code Settings

Otwórz `.vscode/settings.json` i dodaj:

```json
{
  "androidMcpServer.pairingIp": "192.168.1.17",
  "androidMcpServer.pairingPort": "39483",
  "androidMcpServer.pairingCode": "466476",
  "androidMcpServer.connectIp": "192.168.1.17",
  "androidMcpServer.connectPort": "41103"
}
```

Lub bezpośrednio w VS Code:
1. Otwórz Command Palette (⌘+Shift+P lub Ctrl+Shift+P)
2. Wpisz "Preferences: Open Settings (UI)"
3. Wyszukaj "Android MCP Server"
4. Ustaw wartości: Pairing IP, Pairing Port, Pairing Code, Connect IP, Connect Port

## Konfiguracja dla różnych środowisk

### Development (WiFi)
```json
{
  "mcpServers": {
    "android-dev": {
      "command": "node",
      "args": ["/path/to/android-mcp-server/dist/index.js"],
      "env": {
        "ADB_WIFI_CONNECT_IP": "192.168.1.100",
        "ADB_WIFI_CONNECT_PORT": "5555"
      }
    }
  }
}
```

### Production/CI (USB)
```json
{
  "mcpServers": {
    "android-prod": {
      "command": "node",
      "args": ["/path/to/android-mcp-server/dist/index.js"],
      "env": {
        "ADB_WIFI_PAIRING_IP": "",
        "ADB_WIFI_PAIRING_PORT": "",
        "ADB_WIFI_PAIRING_CODE": "",
        "ADB_WIFI_CONNECT_IP": "",
        "ADB_WIFI_CONNECT_PORT": ""
      }
    }
  }
}
```

## Testowanie konfiguracji

Po skonfigurowaniu, możesz przetestować połączenie:

1. Uruchom server
2. Wywołaj tool `adb_devices`:
```json
{
  "name": "adb_devices",
  "arguments": {}
}
```

Powinieneś zobaczyć swoje urządzenie na liście.

## Przełączanie między konfiguracjami

### Z USB na WiFi (runtime)
```json
{
  "name": "adb_wifi_connect",
  "arguments": {
    "ipAddress": "192.168.1.100:5555"
  }
}
```

### Z WiFi na USB (runtime)
```json
{
  "name": "adb_wifi_disconnect",
  "arguments": {}
}
```

Następnie połącz urządzenie przez USB i zrestartuj server.
