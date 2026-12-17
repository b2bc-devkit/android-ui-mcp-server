# ui_click

Android 기기의 UI 요소를 클릭합니다.

## 설명

XPath 셀렉터로 식별된 UI 요소를 클릭하거나, 특정 화면 좌표를 탭합니다. XPath 셀렉터는 실시간 UIAutomator2 UI 계층 구조 덤프에 대해 평가됩니다.

### 일반 XPath 패턴

| 패턴 | 예제 |
|---------|---------|
| 텍스트로 | `//node[@text='Button Text']` |
| 리소스 ID로 | `//node[@resource-id='com.example:id/submit']` |
| 클래스로 | `//node[@class='android.widget.Button']` |
| content-desc로 | `//node[@content-desc='Menu']` |
| 조합 | `//node[@class='android.widget.Button' and @text='OK']` |
| 텍스트 포함 | `//node[contains(@text, 'Hello')]` |

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
| x | number |  | 직접 탭을 위한 X 좌표 |
| xpath | string |  | 요소를 찾기 위한 XPath 셀렉터 |
| y | number |  | 직접 탭을 위한 Y 좌표 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "xpath": "//node[@text='Login']"
}
```
<!-- TOOL_EXAMPLES_END -->
