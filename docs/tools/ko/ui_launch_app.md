# ui_launch_app

패키지 이름으로 Android 기기에서 앱을 실행합니다.

## 설명

패키지 매니저를 사용하여 주어진 앱의 메인 런처 Activity를 찾아 실행합니다. 홈 화면에서 앱 아이콘을 탭하는 것과 동일합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| package | string | ✓ | 실행할 앱의 패키지 이름, 예: `com.example.myapp` |
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
