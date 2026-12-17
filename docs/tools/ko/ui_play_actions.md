# ui_play_actions

이전에 기록된 UI 액션 시퀀스를 재생합니다.

## 설명

기기에서 UI 액션 목록(클릭, 탭, 스와이프, 텍스트 입력, 키 누름, 대기)을 재생합니다. 액션은 직접 제공하거나 이전에 저장된 기록 세션에서 로드할 수 있습니다.

액션은 원래 타이밍과 함께 순서대로 재생됩니다 (선택적 속도 배수 포함).

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| actions | array<object> | ✓ | 재생할 액션 객체 배열 |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 액션 형식

```json
{
  "type": "tap",
  "timestamp": 1000,
  "params": { "x": 540, "y": 960 }
}
```

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "actions": [
    {
      "type": "click",
      "xpath": "//node[@text='Login']"
    }
  ]
}
```
<!-- TOOL_EXAMPLES_END -->
