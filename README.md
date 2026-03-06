# android-ui-mcp-server

Android MCP Server do automatyzacji urządzeń Android przez ADB i UIAutomator.

## Build

- `npm run build` — buduje UI + TypeScript server
- `npm run dev` — uruchamia serwer w trybie developerskim

## Startup WiFi setup (initialize behavior)

- Domyślnie interaktywny startup wizard WiFi **uruchamia się zawsze** przy starcie MCP i otwiera Web UI w przeglądarce.
- Możesz go wyłączyć jawnie przez `ADB_WIFI_STARTUP_PROMPT=0` (lub `false` / `no` / `off`).
- Gdy wizard jest wyłączony (`ADB_WIFI_STARTUP_PROMPT=0`), serwer może użyć wartości środowiskowych (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) bez otwierania UI.

## Wybór urządzenia (`serial`)

Narzędzia wykonujące komendy na urządzeniu wspierają opcjonalne pole `serial`.

### Zachowanie

- jeśli podasz `serial` → komenda idzie na wskazane urządzenie,
- jeśli `serial` nie podasz i jest dokładnie 1 urządzenie `device` → serwer wybierze je automatycznie,
- jeśli `serial` nie podasz i jest >1 urządzenie `device` → serwer zwróci czytelny błąd z listą seriali i przykładem.

Przykładowy błąd:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## Nowe narzędzie: `adb_run_as_shell`

Uruchamia komendę w kontekście UID aplikacji przez `run-as`.

### Parametry

- `packageName` (required) — np. `com.mparted`
- `command` (required) — komenda shell wykonywana pod `run-as`
- `serial` (optional) — docelowe urządzenie

### Przykład użycia

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
}
```

### Wymagania `run-as`

- aplikacja musi być zainstalowana,
- aplikacja musi wspierać `run-as` (debuggable),
- komenda wykonywana jest przez `sh -c` (wspiera redirekcje, `;`, `|`, itp.).

## WebView i Playwright/React tools (`pw_*`)

Narzędzia Playwright/React dla WebView działają na aktywnym połączeniu CDP.

### Zachowanie połączenia

- jeśli nie ma aktywnego połączenia i wykryto **dokładnie 1** WebView → połączenie zostanie zestawione automatycznie,
- jeśli wykryto **więcej niż 1** WebView → trzeba wskazać `packageName` (działa we wszystkich narzędziach `pw_*`, np. `pw_getReactTree`, `pw_click`) albo ręcznie użyć `ui_webview` z komendą `connect`,
- jeśli nie wykryto żadnego WebView → upewnij się, że ekran WebView jest widoczny i `webContentsDebuggingEnabled=true`.

### Równoległe wywołania `pw_*`

- Żądania `pw_*` są serializowane per sesja kontrolera, aby uniknąć wyścigów RPC przy równoległych callach (np. `pw_eval` + `pw_getReactTree`).
- Czas oczekiwania na slot kolejki można zmienić przez `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (domyślnie `20000`).

### Smoke scenario (WebView + `pw_*`)

Poniższa sekwencja pozwala szybko zweryfikować, że kanał CDP i narzędzia `pw_*` działają poprawnie.

1) Lista dostępnych WebView

```json
{
	"command": "list"
}
```

2) (Opcjonalnie) jawne połączenie przy wielu WebView

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) Prosty test JS w WebView

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) Test React tree

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Uwaga: `pw_getReactTree` ma teraz szybki preflight. Gdy w aktualnym WebView nie ma hooka React (`__REACT_DEVTOOLS_GLOBAL_HOOK__`), narzędzie zwróci od razu pustą strukturę i `warning` zamiast czekać na pełny timeout RPC.

Oczekiwany rezultat:
- brak błędu `Not connected to any WebView`,
- poprawna odpowiedź dla `pw_eval`,
- zwrócone drzewo (lub kontrolowany komunikat, jeśli ekran nie jest aplikacją React).

W przypadku nieudanego połączenia `connect` odpowiedź zawiera teraz:
- `error` z konkretną przyczyną (`Reason: ...`),
- `details` (m.in. `packageName`, `socketName`, hint diagnostyczny).

