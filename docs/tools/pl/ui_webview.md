# ui_webview

Interakcja z zawartością WebView przy użyciu protokołu Chrome DevTools Protocol (CDP).

## Opis

Zapewnia interfejs wielokomendowy do automatyzacji treści webowych wewnątrz Android WebViews. Obsługuje łączenie z konkretnym WebView według nazwy pakietu, wykonywanie JavaScript, odpytywanie elementów DOM, nawigację, robienie zrzutów ekranu i odczytywanie logów konsoli.

To narzędzie umożliwia automatyzację treści webowych, która nie jest dostępna przez standardowy UIAutomator, w tym aplikacje hybrydowe, wbudowane przeglądarki, React Native, Cordova i inne frameworki interfejsu oparte na web.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| command | string | ✓ | — | Jedno z: `list`, `connect`, `disconnect`, `querySelector`, `click`, `type`, `evaluate`, `getText`, `findByText`, `screenshot`, `getSource`, `navigate`, `getConsoleLog`, `clearConsoleLog` |
| packageName | string | | — | Nazwa pakietu dla `connect`. Jeśli pominięta, automatycznie łączony jest pierwszy dostępny WebView |
| selector | string | | — | Selektor CSS dla `querySelector` / `click` |
| text | string | | — | Tekst dla `type` / `findByText` |
| script | string | | — | Kod JavaScript dla `evaluate` |
| url | string | | — | URL dla `navigate` |
| lines | number | | 100 | Liczba ostatnich linii logu dla `getConsoleLog` |
| serial | string | | — | Opcjonalny numer seryjny urządzenia |

## Komendy

| Komenda | Opis |
|---------|------|
| `list` | Wyświetl listę wszystkich dostępnych WebViews do debugowania |
| `connect` | Połącz z konkretnym WebView (według nazwy pakietu) |
| `disconnect` | Rozłącz z aktualnym WebView |
| `querySelector` | Znajdź element według selektora CSS |
| `click` | Kliknij element według selektora CSS |
| `type` | Wpisz tekst w aktywnym elemencie |
| `evaluate` | Wykonaj JavaScript i zwróć wynik |
| `getText` | Pobierz całą zawartość tekstową ze strony |
| `findByText` | Znajdź elementy zawierające określony tekst |
| `screenshot` | Zrób zrzut ekranu zawartości WebView |
| `getSource` | Pobierz pełny kod źródłowy HTML strony |
| `navigate` | Nawiguj do adresu URL |
| `getConsoleLog` | Pobierz przechwycone wpisy logu konsoli |
| `clearConsoleLog` | Wyczyść bufor logu konsoli |

## Przykłady

```json
{ "command": "list" }
```

```json
{ "command": "connect", "packageName": "com.example.app" }
```

```json
{ "command": "evaluate", "script": "window.location.href" }
```
