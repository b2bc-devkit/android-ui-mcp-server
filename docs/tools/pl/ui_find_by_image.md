# ui_find_by_image

Znajdź element interfejsu dopasowując obraz szablonu na ekranie.

## Opis

Pobiera obraz szablonu (ze ścieżki pliku lub zakodowany w base64) i wyszukuje go na aktualnym ekranie urządzenia używając dopasowywania szablonów. Zwraca współrzędne ekranu, gdzie szablon został znaleziony.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| templatePath | string | (lub base64) | — | Ścieżka do pliku obrazu szablonu |
| templateBase64 | string | (lub path) | — | Obraz szablonu zakodowany w base64 |
| threshold | number | | 0.8 | Próg dopasowania (0–1). Wyższy = bardziej rygorystyczne dopasowanie |
| returnAll | boolean | | false | Zwróć wszystkie dopasowania powyżej progu. Domyślnie zwraca tylko najlepsze dopasowanie. |
| serial | string | | — | Opcjonalny numer seryjny urządzenia |

## Uwagi

- Obraz szablonu powinien być przyciętym fragmentem ekranu w tej samej rozdzielczości co urządzenie.
- Niższe wartości `threshold` pozwalają na bardziej łagodne dopasowanie, ale mogą zwracać fałszywe dopasowania.

## Przykłady

```json
{
  "templatePath": "/path/to/button_template.png",
  "threshold": 0.9
}
```

```json
{
  "templateBase64": "<base64 string>",
  "returnAll": true,
  "threshold": 0.75
}
```
