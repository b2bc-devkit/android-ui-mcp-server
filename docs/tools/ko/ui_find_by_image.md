# ui_find_by_image

화면에서 템플릿 이미지를 매칭하여 UI 요소를 찾습니다.

## 설명

템플릿 이미지(파일 경로 또는 base64 인코딩)를 가져와 템플릿 매칭을 사용하여 현재 기기 화면에서 검색합니다. 템플릿이 발견된 화면 좌표를 반환합니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 기본값 | 설명 |
|-----------|------|----------|---------|-------------|
| templatePath | string | (또는 base64) | — | 템플릿 이미지 파일 경로 |
| templateBase64 | string | (또는 path) | — | Base64 인코딩된 템플릿 이미지 |
| threshold | number | | 0.8 | 매칭 임계값 (0–1). 높을수록 더 엄격한 매칭 |
| returnAll | boolean | | false | 임계값 이상의 모든 매칭 반환. 기본값은 최적의 매칭만 반환. |
| serial | string | | — | 선택적 기기 시리얼 |

## 참고

- 템플릿 이미지는 기기와 동일한 해상도에서 화면의 크롭된 부분이어야 합니다.
- 낮은 `threshold` 값은 더 관대한 매칭을 허용하지만 오탐이 발생할 수 있습니다.

## 예제

```json
{
  "templatePath": "/path/to/button_template.png",
  "threshold": 0.9
}
```

```json
{
  "templateBase64": "<base64 string>",
  "returnAll": true,
  "threshold": 0.75
}
```
