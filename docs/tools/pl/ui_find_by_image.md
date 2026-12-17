# ui_find_by_image

Znajdź element interfejsu dopasowując obraz szablonu na ekranie.

## Opis

Pobiera obraz szablonu (ze ścieżki pliku lub zakodowany w base64) i wyszukuje go na aktualnym ekranie urządzenia używając dopasowywania szablonów. Zwraca współrzędne ekranu, gdzie szablon został znaleziony.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| serial | string |  | Opcjonalny numer seryjny urządzenia |
| templateBase64 | string | ✓ | Obraz szablonu zakodowany w base64 |
| threshold | number |  | Próg dopasowania (0–1). Wyższy = bardziej rygorystyczne dopasowanie |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Obraz szablonu powinien być przyciętym fragmentem ekranu w tej samej rozdzielczości co urządzenie.
- Niższe wartości `threshold` pozwalają na bardziej łagodne dopasowanie, ale mogą zwracać fałszywe dopasowania.

## Przykłady

<!-- TOOL_EXAMPLES_START -->
```json
{
  "templateBase64": "<base64-encoded-image>"
}
```
<!-- TOOL_EXAMPLES_END -->
