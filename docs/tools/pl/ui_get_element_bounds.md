# ui_get_element_bounds

Pobierz prostokąt ograniczający i współrzędne środka elementu interfejsu.

## Opis

Przeszukuje hierarchię interfejsu w poszukiwaniu elementu pasującego do podanych kryteriów i zwraca jego granice ekranowe (`left`, `top`, `right`, `bottom`) oraz współrzędne środka (`centerX`, `centerY`).

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| className | string | | Nazwa klasy Android, np. `android.widget.Button` |
| text | string | | Dokładne dopasowanie tekstu |
| resourceId | string | | Identyfikator zasobu, np. `com.example:id/submit` |
| contentDesc | string | | Opis zawartości / etykieta dostępności |
| packageName | string | | Filtr nazwy pakietu |
| xpath | string | | Surowy XPath, np. `//node[@text="OK"]` |
| serial | string | | Opcjonalny numer seryjny urządzenia |

Należy podać co najmniej jedno kryterium filtrowania.

## Przykłady

```json
{ "text": "Login" }
```

```json
{ "resourceId": "com.example:id/submit" }
```

```json
{ "xpath": "//node[@text='Settings' and @class='android.widget.TextView']" }
```
