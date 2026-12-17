# pw_react_click

Klika komponent Reacta, rozwiązując jego drzewo fiber i wywołując obsługę bezpośrednio z memoizedProps.

## Opis

W przeciwieństwie do `pw_click`, to narzędzie używa WYŁĄCZNIE ścieżki fiber Reacta — żadne zdarzenia DOM nie są wywoływane. Jest to zalecane podejście dla aplikacji React 18+, gdzie dispatch syntetycznego `MouseEvent` nie propaguje się przez delegację zdarzeń Reacta na głównym kontenerze.

Narzędzie przechodzi w górę drzewa fiber od dopasowanego elementu DOM, aby znaleźć najbliższą obsługę w `memoizedProps` i wywołuje ją z obiektem zdarzenia syntetycznego.

Obsługuje znajdowanie elementów przez selektor CSS (`selector`) lub przez widoczną treść tekstową (`textContent`). Użyj `eventType`, aby wywołać `onClick` (domyślnie), `onContextMenu` lub `onMouseDown`. Użyj `maxFiberDepth`, aby kontrolować, jak głęboko sięga przeszukiwanie drzewa fiber (domyślnie: 15).

Zwraca `success`, `foundAt` (głębokość fiber), `elementTag` oraz `handlerName`.

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| selector | string | | — | Selektor CSS do znalezienia elementu docelowego. Wymagany jest `selector` lub `textContent` |
| textContent | string | | — | Znajduje najbardziej konkretny element, którego textContent zawiera ten ciąg. Preferowane zamiast `selector` dla komponentów Reacta bez stabilnych klas CSS |
| eventType | string | | click | Którą obsługę zdarzenia Reacta wywołać: `click` (onClick), `contextmenu` (onContextMenu) lub `mousedown` (onMouseDown) |
| maxFiberDepth | number | | 15 | Ile poziomów w górę drzewa fiber Reacta przeszukać w poszukiwaniu obsługi |
| payload | object | | — | Dodatkowe właściwości zdarzenia syntetycznego do scalenia (np. `{ clientX: 100, clientY: 200 }`) |
| timeout | number | | 30000 | Limit czasu w milisekundach na oczekiwanie na widoczność elementu przy użyciu `selector` |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Żadne zdarzenia DOM nie są wywoływane — wywoływana jest bezpośrednio tylko obsługa Reacta
- Preferowane zamiast `pw_click` dla aplikacji React 18+
- Użyj `textContent`, gdy cel nie ma stabilnego selektora CSS

## Przykłady

```json
{ "selector": "#submit" }
```

```json
{ "textContent": "Submit", "eventType": "click" }
```

```json
{ "textContent": "Menu", "eventType": "contextmenu" }
```
