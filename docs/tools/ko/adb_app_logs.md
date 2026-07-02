# adb_app_logs

Android 애플리케이션의 포괄적이고 카테고리화된 로그를 가져옵니다.

## 설명

여러 소스에서 로그를 검색하여 카테고리별로 정리합니다: Java/Kotlin 애플리케이션 로그, WebView/React Native/Capacitor JavaScript 콘솔 로그, 네이티브 C/C++ NDK 로그, 시스템 로그(ActivityManager, PackageManager), 크래시 로그(FATAL EXCEPTIONS, ANR, 네이티브 크래시).

증분 폴링(`incrementalMode`)을 지원하여 마지막 호출 이후의 로그만 가져올 수 있습니다 — 중복 항목 없이 지속적인 모니터링에 유용합니다.

로그 필터링은 패키지 이름에서 파생된 PID 기반 필터링과 함께 `adb logcat`을 사용하여 대상 앱의 로그만 반환합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | 애플리케이션의 패키지 이름, 예: `com.example.myapp` |
| lines | number | | 200 | 카테고리당 최대 로그 라인 수 |
| logLevel | string | | `DEBUG` | 최소 레벨: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Java/Kotlin 애플리케이션 로그 포함 |
| includeWebViewLogs | boolean | | true | WebView/React Native JS 콘솔 로그 포함 |
| includeNativeLogs | boolean | | true | 네이티브 C/C++ NDK 로그 포함 |
| includeSystemLogs | boolean | | true | 앱과 관련된 시스템 로그 포함 |
| includeCrashLogs | boolean | | true | 크래시 로그 및 스택 트레이스 포함 |
| since | string | | — | 이 타임스탬프 이후의 로그만 반환 (예: `"MM-DD HH:MM:SS.mmm"`, 또는 `"1h"`, `"30m"`, `"5s"`와 같은 상대적 시간) |
| incrementalMode | boolean | | false | 이 패키지에 대해 마지막으로 이 도구를 호출한 이후의 로그만 반환 |
| clearBuffer | boolean | | false | 읽기 전에 logcat 버퍼 클리어 |
| serial | string | | — | 여러 기기가 연결된 경우 대상 기기 시리얼 |

## 참고

- `includeWebViewLogs`와 `includeAppLogs`가 모두 활성화된 경우 WebView 로그에 중복 항목이 포함될 수 있습니다.
- `incrementalMode`는 MCP 서버 세션 수명 동안 패키지별로 마지막 폴링 타임스탬프를 메모리에서 추적합니다.
- 일회성 과거 쿼리에는 `since`를 사용하고, 반복적인 폴링 루프에는 `incrementalMode`를 사용하세요.

## 예제

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
