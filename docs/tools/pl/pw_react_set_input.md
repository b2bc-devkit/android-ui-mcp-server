# pw_react_set_input

Ustawia wartość w kontrolowanym polu wejściowym Reacta przy użyciu natywnego settera i wywołuje zdarzenia input/change.

## Opis

Ustawia wartość w kontrolowanym polu wejściowym Reacta przy użyciu natywnego settera wartości i wywołując zdarzenia `input`/`change`, aby wyzwolić aktualizacje stanu Reacta. Omija to syntetyczny system zdarzeń Reacta i bezpośrednio aktualizuje wartość pola wejściowego DOM, co jest konieczne dla kontrolowanych komponentów Reacta, które ignorują programowe przypisania `value` dokonywane przez standardową mutację DOM.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor CSS docelowego elementu wejściowego |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| value | string | ✓ | Wartość do ustawienia w polu wejściowym |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga aktywnego połączenia WebView (najpierw użyj `ui_webview connect` lub dowolnego narzędzia `pw_*`)
- Wykorzystuje natywny setter wartości, aby ominąć zabezpieczenie kontrolowanego pola wejściowego Reacta
- Domyślnie wywołuje zdarzenia `input` i `change`, aby wyzwolić aktualizacje stanu Reacta
- Użyj `events`, aby dostosować, które zdarzenia są wywoływane po ustawieniu wartości

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "input[name='email']",
  "value": "user@example.com"
}
```
<!-- TOOL_EXAMPLES_END -->
