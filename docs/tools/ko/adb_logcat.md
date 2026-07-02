# adb_logcat

연결된 Android 기기의 원시 로그를 확인합니다.

## 설명

최근 logcat 출력을 검색하며, 로그 레벨, 패키지 이름 또는 logcat 필터 스펙으로 선택적으로 필터링할 수 있습니다. `packageName`이 제공되고 `strict`가 `true`인 경우, 해당 앱의 PID에서 발생한 로그만 반환됩니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| lines | number | | 100 | 검색할 최근 로그 라인 수 |
| filter | string | | — | logcat 필터 스펙, 예: 오류만 보려면 `*:E`, 특정 태그만 보려면 `MyTag:D *:S` |
| packageName | string | | — | 특정 앱 패키지의 로그 필터링 |
| strict | boolean | | false | `true`이고 `packageName`이 설정된 경우, 앱의 PID로만 필터링 |
| serial | string | | — | 선택적 기기 시리얼 |

## 필터 예제

| 필터 | 의미 |
|--------|---------|
| `*:E` | 모든 태그에서 오류 레벨 이상만 |
| `MyTag:D *:S` | `MyTag`의 디버그, 나머지는 모두 무시 |
| `ActivityManager:I *:S` | ActivityManager의 정보만 |

## 예제

```json
{ "lines": 200, "filter": "*:E" }
```

```json
{
  "packageName": "com.example.app",
  "strict": true,
  "lines": 500
}
```
