# pw_get_react_tree

Pobierz drzewo komponentów React z połączonego WebView.

## Opis

Przechodzi drzewo React Fiber za pomocą wstrzykniętego silnika automatyzacji Playwright i zwraca reprezentację JSON hierarchii komponentów. Przydatne do inspekcji struktury komponentów React, propsów i stanu w hybrydowych lub opartych na React aplikacjach Android.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| selector | string | ✓ | Selektor CSS badanego elementu |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Wymaga, aby aplikacja używała React w WebView
- Duże drzewa mogą wymagać więcej czasu na serializację — zwiększ `timeoutMs` odpowiednio
- Użyj `pw_select_react_component`, aby następnie współdziałać z konkretnym komponentem

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button"
}
```
<!-- TOOL_EXAMPLES_END -->
