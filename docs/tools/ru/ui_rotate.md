# ui_rotate

Повернуть экран устройства.

## Описание

Устанавливает ориентацию экрана в портретный, ландшафтный режим или режим автоматического поворота.

## Параметры

| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| orientation | string | ✓ | `portrait`, `landscape`, `portrait_reverse`, `landscape_reverse` или `auto` |
| serial | string | | Необязательный серийный номер устройства |

## Примеры

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
