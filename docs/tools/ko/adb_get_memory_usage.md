# adb_get_memory_usage

Android 앱의 메모리 사용 통계를 가져옵니다.

## 설명

네이티브 힙, Dalvik 힙, 그래픽, 스택 및 전체 메모리를 포함한 PSS(Proportional Set Size) 분석을 반환합니다. 모든 값은 킬로바이트 단위입니다.

내부적으로 `adb shell dumpsys meminfo <packageName>`를 사용합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| packageName | string | ✓ | 앱 패키지 이름, 예: `com.example.myapp` |
| serial | string | | 여러 기기가 연결된 경우 선택적 기기 시리얼 |

## 예제

```json
{ "packageName": "com.example.myapp" }
```
