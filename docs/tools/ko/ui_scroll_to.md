# ui_scroll_to

요소가 보이도록 화면 또는 스크롤 가능한 컨테이너를 스크롤합니다.

## 설명

지정된 방향으로 대상 요소가 보일 때까지 스크롤하거나, 셀렉터로 식별된 특정 요소까지 스크롤합니다. 네이티브 UI 스크롤 가능 컨테이너를 지원합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| selector | string | | 스크롤할 대상 요소의 XPath 셀렉터 |
| direction | string | | 스크롤 방향: `up`, `down`, `left`, `right` |
| scrollSteps | number | | 스크롤 단계 수 (기본값: 5) |
| containerSelector | string | | 스크롤 가능 컨테이너의 XPath (기본값: 첫 번째 스크롤 가능 뷰) |
| serial | string | | 선택적 기기 시리얼 |

## 예제

요소가 보일 때까지 아래로 스크롤:
```json
{ "selector": "//node[@text='Footer']", "direction": "down" }
```

가로 목록에서 왼쪽으로 스크롤:
```json
{ "direction": "left", "scrollSteps": 3 }
```
