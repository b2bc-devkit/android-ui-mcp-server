# android-ui-mcp-server

Android MCP Server do automatyzacji urządzeń Android przez ADB i UIAutomator.

## Build

- `npm run build` — buduje UI + TypeScript server
- `npm run dev` — uruchamia serwer w trybie developerskim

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

