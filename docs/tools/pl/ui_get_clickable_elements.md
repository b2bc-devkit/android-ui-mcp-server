# ui_get_clickable_elements

Pobierz wszystkie interaktywne (klikalne/fokusowalne) elementy z aktualnej hierarchii interfejsu.

## Opis

Zrzuca aktualną hierarchię interfejsu i zwraca tylko elementy, które są klikalne lub fokusowalne, wraz z ich etykietami tekstowymi, resource ID, content description i środkowymi współrzędnymi stuknięcia.

Użyj tego, gdy potrzebujesz szybko znaleźć wszystkie interaktywne elementy bez analizowania pełnego drzewa interfejsu.

## Parametry

| Parametr | Typ | Wymagany | Domyślnie | Opis |
|----------|-----|----------|-----------|------|
| includeFocusable | boolean | | true | Uwzględnij również elementy fokusowalne, które nie są jawnie klikalne |
| packageName | string | | — | Filtruj według nazwy pakietu — zwróć tylko elementy z tego pakietu |
| serial | string | | — | Numer seryjny urządzenia (opcjonalny, używa pierwszego urządzenia, jeśli pominięty) |

## Przykłady

```json
{}
```

```json
{ "packageName": "com.example.app", "includeFocusable": false }
```
