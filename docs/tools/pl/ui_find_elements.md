# ui_find_elements

Znajdź wszystkie elementy interfejsu pasujące do podanych kryteriów w aktualnej hierarchii widoków.

## Opis

Przeszukuje hierarchię UIAutomator2 (lub DOM WebView) w poszukiwaniu elementów pasujących do jednego lub więcej kryteriów. Obsługuje XPath, nazwę klasy, tekst, resource ID, content description, nazwę pakietu oraz filtry klikalności.

Gdy `webview: true`, odpytuje połączony DOM WebView używając selektora CSS.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| xpath | string | | Surowe wyrażenie XPath. Elementy to tagi `<node>`: `//node[@class="..."]` |
| className | string | | Nazwa klasy Android, np. `android.widget.Button` |
| text | string | | Dokładne dopasowanie tekstu |
| textContains | string | | Częściowe dopasowanie tekstu (podciąg) |
| resourceId | string | | Resource ID, np. `com.example:id/submit` |
| contentDesc | string | | Content description / etykieta dostępności |
| packageName | string | | Filtr nazwy pakietu, np. `com.example.app` |
| clickable | boolean | | Zwróć tylko klikalne elementy |
| maxResults | number | | Maksymalna liczba elementów do zwrócenia (domyślnie: 50) |
| webview | boolean | | Szukaj w połączonym DOM WebView zamiast w natywnym interfejsie |
| cssSelector | string | | Selektor CSS dla trybu WebView (używany, gdy `webview: true`) |
| serial | string | | Opcjonalny numer seryjny urządzenia (tylko tryb natywnego interfejsu) |

## Przykłady

Znajdź wszystkie przyciski:
```json
{ "className": "android.widget.Button" }
```

Znajdź według tekstu:
```json
{ "text": "Login" }
```

Znajdź w WebView według CSS:
```json
{ "webview": true, "cssSelector": "button.submit" }
```
