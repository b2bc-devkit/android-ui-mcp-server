# adb_reverse_port

Zarządzaj odwrotnym przekierowaniem portów ADB z urządzenia do maszyny hosta.

## Opis

Odwrócone przekierowanie portu na urządzeniu Android do portu na maszynie hosta. Pozwala to aplikacjom uruchomionym na urządzeniu łączyć się z usługami działającymi na maszynie deweloperskiej (np. lokalnym serwerem API).

### Akcje

| Akcja | Opis |
|-------|------|
| `add` | Przekieruj `device tcp:<remotePort>` → `host tcp:<localPort>` |
| `remove` | Usuń regułę odwrotnego przekierowania |
| `list` | Wyświetl wszystkie aktywne odwrotne przekierowania |

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| action | string | ✓ | `add`, `remove` lub `list` |
| remotePort | number | (add/remove) | Port TCP po stronie urządzenia |
| localPort | number | (add) | Port TCP po stronie hosta, do którego przekierować |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{ "action": "add", "remotePort": 3000, "localPort": 3000 }
```

```json
{ "action": "list" }
```
