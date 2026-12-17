# adb_pull

연결된 Android 기기에서 로컬 머신으로 파일을 가져옵니다.

## 설명

`adb pull`을 사용하여 기기의 파일 시스템에서 로컬 경로로 파일을 전송합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| localPath | string | ✓ | 파일이 저장될 로컬 경로 |
| remotePath | string | ✓ | 기기의 경로, 예: `/sdcard/DCIM/photo.jpg` |
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
