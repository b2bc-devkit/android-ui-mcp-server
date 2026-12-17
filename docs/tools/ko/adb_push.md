# adb_push

로컬 머신에서 연결된 Android 기기로 파일을 전송합니다.

## 설명

`adb push`를 사용하여 로컬 파일을 기기의 파일 시스템으로 전송합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| localPath | string | ✓ | 전송할 파일의 로컬 경로 |
| remotePath | string | ✓ | 파일이 저장될 기기의 원격 경로 |
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
