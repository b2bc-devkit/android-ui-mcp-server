# ui_ocr

OCR(광학 문자 인식)을 사용하여 화면에서 텍스트를 추출합니다.

## 설명

스크린샷을 캡처하고 OCR을 실행하여 화면 또는 특정 영역에서 표시되는 텍스트를 추출합니다. 감지된 각 텍스트 블록에 대해 텍스트와 바운딩 박스 좌표를 반환합니다.

이미지, 커스텀 폰트 또는 동적으로 그려진 뷰로 렌더링된 텍스트를 읽는 데 유용합니다. 이러한 경우 UIAutomator 접근성 트리에는 텍스트 속성이 없습니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| language | string |  | `eng` | OCR 언어 코드(기본값: eng). 예: eng, pol, deu, fra, spa |
| region | object |  | — | OCR 전 특정 화면 영역으로 크롭 |
| returnWords | boolean |  | `false` | 단어 수준 경계 상자를 결과에 포함(기본값: false) |
| serial | string |  | — | 선택적 기기 시리얼 |
<!-- TOOL_PARAMETERS_END -->

## 예제

전체 화면 OCR:
```json
{}
```

영역 OCR:
```json
{
  "region": { "x": 0, "y": 200, "width": 1080, "height": 300 }
}
```
