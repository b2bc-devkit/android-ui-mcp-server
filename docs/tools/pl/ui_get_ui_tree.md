# ui_get_ui_tree

Zrzuć pełne drzewo dostępności interfejsu aktualnego ekranu.

## Opis

Zwraca surową hierarchię XML UIAutomator2 wszystkich widocznych elementów interfejsu. Przydatne do zrozumienia pełnej struktury ekranu, inspekcji atrybutów elementów i budowania selektorów XPath.

Dane wyjściowe mogą być duże dla złożonych ekranów. Użyj `ui_find_elements` lub `ui_get_clickable_elements` do ukierunkowanych zapytań.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

```json
{}
```
