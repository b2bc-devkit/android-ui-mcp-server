# adb_hot_reload

앱 데이터와 권한을 보존하면서 재빌드된 APK를 핫 리로드합니다.

## 설명

기존 설치 위에 새 APK를 설치하고(앱 데이터와 권한 유지), 앱을 중지한 후 다시 시작합니다. 전체 재설치보다 빠르며 사용자 데이터 손실이나 권한 재부여를 방지합니다.

이 도구는 MCP 서버 세션 수명 동안 마지막으로 사용한 `apkPath`와 `packageName`을 메모리에 캐시합니다. 동일한 세션 내에서 반복 호출 시 둘 다 생략할 수 있으며 캐시된 값이 재사용됩니다 — 첫 번째 호출 후 인수 없이 `adb_hot_reload`를 호출하면 됩니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| apkPath | string |  | Local path to the rebuilt APK. Optional after the first call — the last used path per package is cached for the server session |
| package | string |  | 앱의 패키지 이름. 첫 호출 시 필수; 이후 호출을 위해 캐시됩니다. |
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 참고

- 앱이 아직 설치되지 않은 경우, 도구는 새로운 설치로 대체됩니다.
- 캐싱은 현재 MCP 서버 세션 동안만 지속됩니다; 서버를 재시작하면 초기화됩니다.

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
