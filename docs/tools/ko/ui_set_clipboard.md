# ui_set_clipboard

Android 클립보드 콘텐츠를 주어진 텍스트 값으로 설정합니다.

## 설명

주어진 텍스트를 기기 클립보드에 씁니다. 이 텍스트는 사용자 또는 자동화에서 Ctrl+V / `ui_press_key paste`를 사용하여 붙여넣을 수 있습니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
| text | string | ✓ | 클립보드에 쓸 텍스트 |
<!-- TOOL_PARAMETERS_END -->

## 예제

```json
{ "text": "Hello from clipboard!" }
```
