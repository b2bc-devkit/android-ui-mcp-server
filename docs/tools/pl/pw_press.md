# pw_press

Naciśnij klawisz klawiatury w kontekście wybranego elementu w WebView.

## Opis

Lokalizuje element za pomocą wstrzykniętego silnika automatyzacji Playwright i naciska określony klawisz klawiatury. Przydatne do wysyłania formularzy (Enter), przełączania pól wyboru (Space) lub wyzwalania skrótów klawiszowych.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| key | string | ✓ | Klawisz klawiatury do naciśnięcia (np. `Enter`, `Space`, `Tab`, `Escape`, `ArrowDown`) |
| serial | string |  | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "key": "Enter"
}
```
<!-- TOOL_EXAMPLES_END -->
