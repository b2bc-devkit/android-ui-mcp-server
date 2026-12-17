# adb_install

연결된 Android 기기에 APK 파일을 설치합니다.

## 설명

`adb install`을 사용하여 지정된 APK를 설치합니다. 기존 버전 위에 재설치(데이터 유지) 및 설치 시 모든 런타임 권한 자동 부여를 지원합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| apkPath | string | ✓ | 설치할 APK 파일 경로 |
| replace | boolean |  | 이미 설치된 경우 재설치 (데이터 유지) |
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "apkPath": "/path/to/app-debug.apk"
}
```
<!-- TOOL_EXAMPLES_END -->
