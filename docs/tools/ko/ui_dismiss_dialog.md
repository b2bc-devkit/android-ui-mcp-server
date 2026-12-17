# ui_dismiss_dialog

대화상자 또는 권한 팝업에서 버튼을 자동으로 찾아 클릭합니다.

## 설명

UI 계층 구조를 스캔하여 일반적인 대화상자/팝업 버튼 라벨을 찾고 적절한 버튼을 클릭합니다. 이 도구는 정확한 버튼 텍스트를 알 필요 없이 시스템 권한 대화상자, 확인 대화상자 및 커스텀 알림 대화상자를 처리합니다.

### 내장 라벨 세트

- **수락** (기본값): Allow, OK, Grant, Accept, Yes, Confirm, Continue, Proceed, Agree, Sure, Done
- **거부**: Deny, Cancel, No, Decline, Disagree, Close, Dismiss, Skip, Not Now, Never

커스텀 라벨은 내장 세트보다 먼저 확인됩니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| buttonText | string |  | 클릭할 대화 상자 버튼의 텍스트(기본값 "OK") |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
