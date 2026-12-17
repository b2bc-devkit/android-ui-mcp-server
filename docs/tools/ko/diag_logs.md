# diag_logs

MCP 서버 자체의 내부 진단 로그를 읽습니다 — 관리 UI의 진단 패널에 표시되는 것과 동일한 스트림입니다.

## 설명

서버의 내부 로그 링 버퍼에서 최근 라인을 반환합니다(최대 1000라인 보관). 이것은 서버 자체의 런타임 출력입니다: 무선 페어링 및 mDNS 검색, adb 서버 상태와 재시작, scrcpy 실시간 미리보기와 UIAutomator2 라이프사이클, 에뮬레이터 추적, MCP 클라이언트 연결 및 도구 호출 추적.

이 도구는 서버 자체를 진단하는 데 사용합니다 — 페어링이 실패한 이유, 디바이스가 검색되었는지, 도구 호출 중 무슨 일이 있었는지. **Android 디바이스**의 로그에는 `adb_logcat` 또는 `adb_app_logs`를 사용하세요.

각 라인은 `[<rfc3339 타임스탬프>] [<레벨>] <메시지>` 형식으로 자체 설명적이며, 메시지 텍스트는 보통 `[ADB]`, `[DAEMON]`, `[SCRCPY]`, `[UIA2]`, `[EMULATOR]`, `[NET]`, `[MCP]` 같은 대괄호 컴포넌트 태그로 시작합니다. 일부 상태 라인(마법사 진행, 터미널 에코)에는 타임스탬프/레벨 접두사가 없으며 `info` 레벨, 컴포넌트 `other`로 처리됩니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| component | string |  | 정규 컴포넌트 태그 필터(소문자, 예: `adb`, `daemon`, `scrcpy`, `uia2`, `emulator`, `net`, `diagnostics`; 태그 없는 라인은 `other`) |
| count | number |  | 반환할 가장 최근 일치 라인 수(최대 1000) |
| level | string |  | 최소 심각도: `trace`, `debug`, `info`, `warn` 또는 `error`. `warn`은 경고와 오류를, `error`는 오류만 반환합니다 |
| search | string |  | 원시 라인에 대한 대소문자 무관 부분 문자열 필터(예: 디바이스 시리얼, IP 엔드포인트, `track-devices`) |
<!-- TOOL_PARAMETERS_END -->

## 결과 필드

| 필드 | 설명 |
|-------|-------------|
| lines | 일치하는 로그 라인, 오래된 것부터 |
| count | 반환된 라인 수 |
| matched | `count`로 자르기 전 필터와 일치하는 전체 라인 수 |
| bufferLines | 서버 버퍼에 현재 보관된 전체 라인 수 |
| components | 버퍼에 존재하는 컴포넌트 태그의 정렬된 목록 — `component` 필터 값을 찾는 데 도움 |

## 예제

```json
{ "count": 200, "level": "warn" }
```

```json
{ "component": "adb", "level": "error", "count": 50 }
```

```json
{ "search": "emulator-5554", "count": 100 }
```
