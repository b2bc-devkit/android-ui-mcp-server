# adb_screenshot

Zrób zrzut ekranu podłączonego urządzenia Android.

## Opis

Przechwytuje aktualny ekran i zwraca go jako PNG zakodowany w base64. Opcjonalnie przycina do określonego regionu ekranu.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Opis |
|-----------|------|----------|-------------|
| outputPath | string |  | Lokalna ścieżka do zapisania zrzutu ekranu (opcjonalne — używa katalogu tymczasowego, jeśli nie podano) |
| quality | number |  | Opcjonalna jakość JPEG (1-100). Jeśli podana, mimeType powinien być image/jpeg (na razie nadal zwracany jest PNG) |
| region | object |  | Przytnij do określonego regionu ekranu w pikselach |
| scale | number |  | Opcjonalny współczynnik skalowania zrzutu ekranu |
| serial | string |  | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |
<!-- TOOL_PARAMETERS_END -->

## Uwagi

- Zawsze zwraca PNG zakodowany w base64 niezależnie od `outputPath`.
- Użyj `region` do przyciętych zrzutów ekranu, np. aby przechwycić tylko obszar konkretnego elementu interfejsu.

## Przykłady

Pełny ekran:
```json
{}
```

Przytnij region:
```json
{
  "region": { "x": 0, "y": 0, "width": 400, "height": 200 }
}
```
