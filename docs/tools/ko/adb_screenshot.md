# adb_screenshot

연결된 Android 기기의 스크린샷을 캡처합니다.

## 설명

현재 화면을 캡처하여 base64 인코딩된 PNG로 반환합니다. 선택적으로 화면의 특정 영역으로 크롭할 수 있습니다.

## 파라미터

| 파라미터 | 타입 | 필수 | 설명 |
|-----------|------|----------|-------------|
| outputPath | string | | 스크린샷을 저장할 로컬 경로 (선택적 — 제공하지 않으면 임시 디렉토리 사용) |
| region | object | | 픽셀 단위로 특정 화면 영역으로 크롭 |
| region.x | number | (region 사용 시) | 영역의 왼쪽 가장자리 (픽셀) |
| region.y | number | (region 사용 시) | 영역의 상단 가장자리 (픽셀) |
| region.width | number | (region 사용 시) | 영역의 너비 (픽셀) |
| region.height | number | (region 사용 시) | 영역의 높이 (픽셀) |
| serial | string | | 여러 기기가 연결된 경우 선택적 기기 시리얼 |

## 참고

- `outputPath`와 관계없이 항상 base64 인코딩된 PNG를 반환합니다.
- 크롭된 스크린샷을 위해 `region`을 사용하세요. 예: 특정 UI 요소 영역만 캡처.

## 예제

전체 화면:
```json
{}
```

크롭된 영역:
```json
{
  "region": { "x": 0, "y": 0, "width": 400, "height": 200 }
}
```
