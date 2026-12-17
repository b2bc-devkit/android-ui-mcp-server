# pw_react_click

파이버 트리를 해결하고 memoizedProps에서 핸들러를 직접 호출하여 React 컴포넌트를 클릭합니다.

## 설명

`pw_click`과 달리 이 도구는 React 파이버 경로만 사용하며 DOM 이벤트를 디스패치하지 않습니다. 이는 합성 `MouseEvent` 디스패치가 루트 컨테이너의 React 이벤트 위임을 통해 전파되지 않는 React 18+ 앱에 권장되는 접근 방식입니다.

이 도구는 매치된 DOM 요소에서 파이버 트리를 따라 올라가 `memoizedProps`에서 가장 가까운 핸들러를 찾고 합성 이벤트 객체를 전달하여 호출합니다.

CSS 셀렉터(`selector`) 또는 보이는 텍스트 콘텐츠(`textContent`)로 요소를 찾을 수 있습니다. `eventType`을 사용하여 `onClick`(기본값), `onContextMenu`, 또는 `onMouseDown`을 트리거합니다. `maxFiberDepth`를 사용하여 파이버 트리 탐색 깊이를 제어합니다 (기본값: 15).

`success`, `foundAt`(파이버 깊이), `elementTag`, `handlerName`을 반환합니다.

## 매개변수

| 매개변수 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| selector | string | | — | 대상 요소를 찾기 위한 CSS 셀렉터. `selector` 또는 `textContent` 중 하나가 필요 |
| textContent | string | | — | textContent가 이 문자열을 포함하는 가장 구체적인 요소를 찾습니다. 안정적인 CSS 클래스가 없는 React 컴포넌트에는 `selector`보다 권장 |
| eventType | string | | click | 호출할 React 이벤트 핸들러: `click`(onClick), `contextmenu`(onContextMenu), 또는 `mousedown`(onMouseDown) |
| maxFiberDepth | number | | 15 | React 파이버 트리에서 핸들러를 검색하기 위해 몇 단계 위로 탐색할지 |
| payload | object | | — | 병합할 추가 합성 이벤트 속성 (예: `{ clientX: 100, clientY: 200 }`) |
| timeout | number | | 30000 | `selector` 사용 시 요소 가시성을 기다리는 타임아웃 (밀리초) |
| timeoutMs | number | | 30000 | CDP RPC 타임아웃 (밀리초) |
| packageName | string | | — | WebView를 명시적으로 선택하기 위한 패키지 이름 (선택 사항) |

## 참고사항

- 활성 WebView 연결이 필요합니다 (먼저 `ui_webview connect` 또는 임의의 `pw_*` 도구를 사용하세요)
- DOM 이벤트가 디스패치되지 않으며 React 핸들러만 직접 호출됩니다
- React 18+ 앱에서는 `pw_click`보다 권장됩니다
- 대상에 안정적인 CSS 셀렉터가 없으면 `textContent`를 사용하세요

## 예제

```json
{ "selector": "#submit" }
```

```json
{ "textContent": "Submit", "eventType": "click" }
```

```json
{ "textContent": "Menu", "eventType": "contextmenu" }
```
