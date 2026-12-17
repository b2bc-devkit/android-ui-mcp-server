# pw_select_react_component

Wybierz komponent React w WebView używając selektora react=.

## Opis

Znajduje i wybiera komponent React w połączonym WebView używając składni selektora `react=` Playwright. Zwraca informacje o instancji komponentu, jego propsach i węźle DOM. Przydatne jako pierwszy krok przed współdziałaniem z elementami specyficznymi dla React.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor w stylu Playwright |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Nazwy komponentów rozróżniają wielkość liter
- Filtry propsów (`[prop=value]`) są opcjonalne
- Użyj najpierw `pw_get_react_tree`, aby odkryć nazwy komponentów

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
