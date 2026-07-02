# ui_ocr

使用 OCR（光学字符识别）从屏幕中提取文本。

## 描述

截取屏幕截图并运行 OCR，从整个屏幕或特定区域中提取可见文本。返回文本以及每个检测到的文本块的边界框坐标。

适用于读取以图片、自定义字体或动态绘制的视图中渲染的文本，这些场景下 UIAutomator 无障碍树中没有文本属性。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| region | object | | OCR 前裁剪到特定屏幕区域 |
| region.x | number | | 左边缘，以像素为单位 |
| region.y | number | | 上边缘，以像素为单位 |
| region.width | number | | 宽度，以像素为单位 |
| region.height | number | | 高度，以像素为单位 |
| serial | string | | 可选设备序列号 |

## 示例

全屏 OCR：
```json
{}
```

区域 OCR：
```json
{
  "region": { "x": 0, "y": 200, "width": 1080, "height": 300 }
}
```
