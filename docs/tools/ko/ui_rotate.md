# ui_rotate

기기 화면을 회전합니다.

## 설명

화면 방향을 세로, 가로 또는 자동 회전 모드로 설정합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| orientation | string | ✓ | `portrait`, `landscape`, `portrait_reverse`, `landscape_reverse`, 또는 `auto` |
| serial | string | | 선택적 기기 시리얼 |

## 예제

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
