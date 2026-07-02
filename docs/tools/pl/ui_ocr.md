# ui_ocr

Rozpoznaj tekst na ekranie używając OCR (optycznego rozpoznawania znaków).

## Opis

Przechwytuje zrzut ekranu i uruchamia OCR, aby rozpoznać widoczny tekst na ekranie lub w określonym regionie. Zwraca tekst wraz ze współrzędnymi prostokąta ograniczającego dla każdego wykrytego bloku tekstu.

Przydatne do odczytywania tekstu renderowanego w obrazach, niestandardowych czcionkach lub dynamicznie rysowanych widokach, gdzie drzewo dostępności UIAutomator nie ma atrybutów tekstowych.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| region | object | | Przytnij do określonego regionu ekranu przed OCR |
| region.x | number | | Lewa krawędź w pikselach |
| region.y | number | | Górna krawędź w pikselach |
| region.width | number | | Szerokość w pikselach |
| region.height | number | | Wysokość w pikselach |
| serial | string | | Opcjonalny numer seryjny urządzenia |

## Przykłady

OCR całego ekranu:
```json
{}
```

OCR wybranego regionu:
```json
{
  "region": { "x": 0, "y": 200, "width": 1080, "height": 300 }
}
```
