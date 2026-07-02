# adb_screenshot

Zrób zrzut ekranu podłączonego urządzenia Android.

## Opis

Przechwytuje aktualny ekran i zwraca go jako PNG zakodowany w base64. Opcjonalnie przycina do określonego regionu ekranu.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| outputPath | string | | Lokalna ścieżka do zapisania zrzutu ekranu (opcjonalne — używa katalogu tymczasowego, jeśli nie podano) |
| region | object | | Przytnij do określonego regionu ekranu w pikselach |
| region.x | number | (jeśli region) | Lewa krawędź regionu w pikselach |
| region.y | number | (jeśli region) | Górna krawędź regionu w pikselach |
| region.width | number | (jeśli region) | Szerokość regionu w pikselach |
| region.height | number | (jeśli region) | Wysokość regionu w pikselach |
| serial | string | | Opcjonalny numer seryjny urządzenia, gdy podłączonych jest wiele urządzeń |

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
