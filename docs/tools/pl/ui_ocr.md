# ui_ocr

Rozpoznaj tekst na ekranie używając OCR (optycznego rozpoznawania znaków).

## Opis

Przechwytuje zrzut ekranu i uruchamia OCR, aby rozpoznać widoczny tekst na ekranie lub w określonym regionie. Zwraca tekst wraz ze współrzędnymi prostokąta ograniczającego dla każdego wykrytego bloku tekstu.

Przydatne do odczytywania tekstu renderowanego w obrazach, niestandardowych czcionkach lub dynamicznie rysowanych widokach, gdzie drzewo dostępności UIAutomator nie ma atrybutów tekstowych.

## Parametry

<!-- TOOL_PARAMETERS_START -->
| Parametr | Typ | Wymagany | Domyślnie | Opis |
|-----------|------|----------|---------|-------------|
| language | string |  | `eng` | Kod języka OCR (domyślnie: eng). Przykłady: eng, pol, deu, fra, spa |
| region | object |  | — | Przytnij do określonego regionu ekranu przed OCR |
| returnWords | boolean |  | `false` | Dołącz ramki ograniczające na poziomie słów do wyniku (domyślnie: false) |
| serial | string |  | — | Opcjonalny numer seryjny urządzenia |
<!-- TOOL_PARAMETERS_END -->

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
