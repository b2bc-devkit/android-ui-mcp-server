# ui_find_by_image

화면에서 템플릿 이미지를 매칭하여 UI 요소를 찾습니다.

## 설명

템플릿 이미지(파일 경로 또는 base64 인코딩)를 가져와 템플릿 매칭을 사용하여 현재 기기 화면에서 검색합니다. 템플릿이 발견된 화면 좌표를 반환합니다.

## 파라미터

<!-- TOOL_PARAMETERS_START -->
| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| serial | string |  | 선택적 기기 시리얼 |
| templateBase64 | string | ✓ | Base64 인코딩된 템플릿 이미지 |
| threshold | number |  | 매칭 임계값 (0–1). 높을수록 더 엄격한 매칭 |
<!-- TOOL_PARAMETERS_END -->

## 참고

- 템플릿 이미지는 기기와 동일한 해상도에서 화면의 크롭된 부분이어야 합니다.
- 낮은 `threshold` 값은 더 관대한 매칭을 허용하지만 오탐이 발생할 수 있습니다.

## 예제

<!-- TOOL_EXAMPLES_START -->
```json
{
  "templateBase64": "<base64-encoded-image>"
}
```
<!-- TOOL_EXAMPLES_END -->
