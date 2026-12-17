# adb_forward_port

호스트 머신과 Android 기기 간의 ADB 포트 포워딩을 관리합니다.

## 설명

호스트 머신의 로컬 TCP 포트를 기기의 포트 또는 abstract 소켓으로 포워딩합니다. 역방향 포워딩(기기 → 호스트)과 기존 포워딩 나열 또는 제거도 지원합니다.

### 액션

| 액션 | 설명 |
|--------|-------------|
| `add` | `호스트 tcp:<localPort>` → `기기 <remote>` 포워딩 |
| `remove` | `localPort`에 대한 포워딩 규칙 제거 |
| `list` | 활성 포트 포워딩 전체 나열 |

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`, `remove`, 또는 `list` |
| localPort | number | (add/remove) | 호스트 측 TCP 포트 |
| remote | string | (add) | 기기 대상, 예: `tcp:8080` 또는 `localabstract:my_socket` |
| serial | string | | 선택적 기기 시리얼 |

## 예제

```json
{ "action": "add", "localPort": 8080, "remote": "tcp:8080" }
```

```json
{ "action": "list" }
```

```json
{ "action": "remove", "localPort": 8080 }
```
