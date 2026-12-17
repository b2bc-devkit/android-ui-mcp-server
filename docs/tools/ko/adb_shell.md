# adb_shell

연결된 Android 기기에서 쉘 명령을 실행합니다.

## 설명

`adb shell`을 통해 임의의 쉘 명령을 실행하고 출력을 반환합니다. 기기 상태 조회, 패키지 관리, 파일 시스템 검사 등에 사용할 수 있습니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| command | string | ✓ | 실행할 쉘 명령 |
| runAs | string |  | `run-as <package>` 컨텍스트로 명령을 실행할 선택적 패키지 이름 |
| serial | string |  | 여러 기기가 연결된 경우 선택적 기기 시리얼 |
| timeoutMs | number |  | 밀리초 단위의 선택적 타임아웃 힌트 |
<!-- TOOL_PARAMETERS_END -->

## 주요 명령어

| 명령어 | 설명 |
|---------|-------------|
| `pm list packages` | 설치된 모든 패키지 나열 |
| `pm list packages -3` | 서드파티 패키지만 나열 |
| `dumpsys battery` | 배터리 상태 |
| `getprop ro.build.version.release` | Android 버전 |
| `settings get global airplane_mode_on` | 전역 설정 가져오기 |
| `input keyevent 26` | 전원 버튼 누르기 |

## 예제

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
