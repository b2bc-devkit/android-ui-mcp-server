# ui_press_key

Android 기기에 키 이벤트를 전송합니다.

## 설명

`adb shell input keyevent`를 통해 `KEYCODE_*` 이벤트를 전송합니다. 이름이 지정된 키(예: `home`, `back`, `enter`, `volume_up`)와 직접 숫자 키 코드를 지원합니다.

### 일반 키 이름

| 키 | 설명 |
|-----|-------------|
| `home` | 홈 버튼 (KEYCODE_HOME) |
| `back` | 뒤로 버튼 (KEYCODE_BACK) |
| `enter` | Enter 키 |
| `space` | 스페이스바 |
| `delete` / `backspace` | Delete/백스페이스 |
| `volume_up` / `volume_down` | 볼륨 키 |
| `power` | 전원 버튼 |
| `dpad_up/down/left/right` | D-pad 탐색 |
| `copy` / `paste` / `cut` | 클립보드 단축키 |
| `screenshot` | 스크린샷 키 |
| `app_switch` | 최근 앱 키 |
| `escape` | Escape 키 |

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| keycode | string | ✓ | 키 이름 (표 참조) 또는 숫자 Android 키 코드 |
| serial | string |  | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "keycode": "KEYCODE_BACK"
}
```
<!-- TOOL_EXAMPLES_END -->
