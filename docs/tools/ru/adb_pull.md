# adb_pull

Скачать файл с подключённого Android-устройства на локальную машину.

## Описание

Передаёт файл из файловой системы устройства по локальному пути с помощью `adb pull`.

## Параметры

<!-- TOOL_PARAMETERS_START -->
| Параметр | Тип | Обязательный | Описание |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Локальный путь для сохранения файла |
| remotePath | string | ✓ | Путь на устройстве, например `/sdcard/DCIM/photo.jpg` |
| serial | string |  | Необязательный серийный номер устройства при подключении нескольких устройств |
<!-- TOOL_PARAMETERS_END -->

## Примеры

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
