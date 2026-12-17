# pw_set_value

Playwright 스타일 셀렉터를 사용하여 WebView의 입력 요소 값을 설정합니다.

## 설명

주입된 Playwright 자동화 엔진을 통해 입력 요소의 `.value` 속성을 직접 설정하고 적절한 이벤트(`input`, `change`)를 디스패치합니다. `pw_fill`과 달리 더 낮은 수준이며 일부 프레임워크 수준의 이벤트 핸들러를 우회할 수 있습니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | ✓ | — | Playwright 스타일 셀렉터 |
| value | string | ✓ | — | 입력 요소에 설정할 값 |
| timeout | number | | 브라우저 기본값 | Playwright 작업 타임아웃 (밀리초) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | 명시적 WebView 선택을 위한 선택적 패키지 이름 |

## 참고

- React/Angular/Vue 입력의 경우 프레임워크 변경 감지를 올바르게 트리거하려면 `pw_fill`을 선호하세요
- 직접 속성 할당이 필요한 경우 `pw_set_value`를 사용하세요

## 예제

```json
{ "selector": "input#quantity", "value": "5" }
```
