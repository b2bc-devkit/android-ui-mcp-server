# adb_logcat

연결된 Android 기기의 원시 로그를 확인합니다.

## 설명

최근 logcat 출력을 검색하며, 로그 레벨, 패키지 이름 또는 logcat 필터 스펙으로 선택적으로 필터링할 수 있습니다. `packageName`이 제공되고 `strict`가 `true`인 경우, 해당 앱의 PID에서 발생한 로그만 반환됩니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| count | number |  | 검색할 최근 로그 라인 수 |
| filter | string |  | logcat 필터 스펙, 예: 오류만 보려면 `*:E`, 특정 태그만 보려면 `MyTag:D *:S` |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 필터 예제

| 필터 | 의미 |
|--------|---------|
| `*:E` | 모든 태그에서 오류 레벨 이상만 |
| `MyTag:D *:S` | `MyTag`의 디버그, 나머지는 모두 무시 |
| `ActivityManager:I *:S` | ActivityManager의 정보만 |

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "count": 100,
  "filter": "*:E"
}
```
<!-- TOOL_EXAMPLES_END -->
