# pw_react_set_input

Ustawia wartość w kontrolowanym polu wejściowym Reacta przy użyciu natywnego settera i wywołuje zdarzenia input/change.

## Opis

Ustawia wartość w kontrolowanym polu wejściowym Reacta przy użyciu natywnego settera wartości i wywołując zdarzenia `input`/`change`, aby wyzwolić aktualizacje stanu Reacta. Omija to syntetyczny system zdarzeń Reacta i bezpośrednio aktualizuje wartość pola wejściowego DOM, co jest konieczne dla kontrolowanych komponentów Reacta, które ignorują programowe przypisania `value` dokonywane przez standardową mutację DOM.

## Parametry

| Parametr | Typ | Wymagany | Domyślny | Opis |
|-----------|------|----------|---------|-------------|
| selector | string | yes | — | Selektor CSS docelowego elementu wejściowego |
| value | string | yes | — | Wartość do ustawienia w polu wejściowym |
| events | string[] | | ["input", "change"] | Zdarzenia do wywołania po ustawieniu wartości |
| timeoutMs | number | | 30000 | Limit czasu CDP RPC w milisekundach |
| packageName | string | | — | Opcjonalna nazwa pakietu do jawnego wyboru WebView |

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Wykorzystuje natywny setter wartości, aby ominąć zabezpieczenie kontrolowanego pola wejściowego Reacta
- Domyślnie wywołuje zdarzenia `input` i `change`, aby wyzwolić aktualizacje stanu Reacta
- Użyj `events`, aby dostosować, które zdarzenia są wywoływane po ustawieniu wartości

## Przykłady

```json
{ "selector": "#email", "value": "user@example.com" }
```

```json
{ "selector": "input[name='qty']", "value": "3", "events": ["input"] }
```
