# adb_forward_port

Zarządzaj przekierowaniem portów ADB między maszyną hosta a urządzeniem Android.

## Opis

Przekieruj lokalny port TCP na maszynie hosta do portu lub gniazda abstrakcyjnego na urządzeniu. Obsługuje również przekierowanie odwrotne (urządzenie → host) oraz wyświetlanie lub usuwanie istniejących przekierowań.

### Akcje

| Akcja | Opis |
|-------|------|
| `add` | Przekieruj `host tcp:<localPort>` → `device <remote>` |
| `remove` | Usuń regułę przekierowania dla `localPort` |
| `list` | Wyświetl wszystkie aktywne przekierowania portów |

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| action | string | ✓ | `add`, `remove` lub `list` |
| localPort | number | (add/remove) | Port TCP po stronie hosta |
| remote | string | (add) | Cel urządzenia, np. `tcp:8080` lub `localabstract:my_socket` |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

```json
{ "action": "add", "localPort": 8080, "remote": "tcp:8080" }
```

```json
{ "action": "list" }
```

```json
{ "action": "remove", "localPort": 8080 }
```
