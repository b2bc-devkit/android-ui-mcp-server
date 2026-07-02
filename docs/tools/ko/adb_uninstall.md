# adb_uninstall

연결된 Android 기기에서 애플리케이션을 제거합니다.

## 설명

`adb uninstall`을 사용하여 지정된 앱을 기기에서 제거합니다. 제거 후 앱의 데이터 및 캐시 디렉토리를 유지하도록 선택할 수 있습니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | 제거할 앱의 패키지 이름, 예: `com.example.app` |
| keepData | boolean | | false | 제거 후 앱 데이터 및 캐시 디렉토리 유지 |
| serial | string | | — | 여러 기기가 연결된 경우 선택적 기기 시리얼 |

## 예제

```json
{ "packageName": "com.example.app" }
```

```json
{ "packageName": "com.example.app", "keepData": true }
```
