# adb_reverse_port

기기에서 호스트 머신으로의 ADB 역방향 포트 포워딩을 관리합니다.

## 설명

Android 기기의 포트를 호스트 머신의 포트로 역방향 포워딩합니다. 이를 통해 기기에서 실행 중인 앱이 개발 머신에서 실행 중인 서비스(예: 로컬 API 서버)에 연결할 수 있습니다.

### 액션

| 액션 | 설명 |
|--------|-------------|
| `add` | `기기 tcp:<remotePort>` → `호스트 tcp:<localPort>` 포워딩 |
| `remove` | 역방향 포워딩 규칙 제거 |
| `list` | 활성 역방향 포워딩 전체 나열 |

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| local | string | ✓ | 로컬 엔드포인트 지정(예: 'tcp:8080') |
| remote | string | ✓ | 기기 대상, 예: `tcp:8080` 또는 `localabstract:my_socket` |
| serial | string | ✓ | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "serial": "emulator-5554",
  "remote": "tcp:8080",
  "local": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
