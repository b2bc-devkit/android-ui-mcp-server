# adb_screenshot

截取已连接 Android 设备的屏幕截图。

## 描述

截取当前屏幕并返回 base64 编码的 PNG。可选裁剪到屏幕的特定区域。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| outputPath | string | | 保存截图的本地路径（可选——未提供时使用临时目录） |
| region | object | | 裁剪到特定的屏幕区域（像素） |
| region.x | number | (如果使用 region) | 区域左边缘（像素） |
| region.y | number | (如果使用 region) | 区域上边缘（像素） |
| region.width | number | (如果使用 region) | 区域宽度（像素） |
| region.height | number | (如果使用 region) | 区域高度（像素） |
| serial | string | | 连接多个设备时的可选设备序列号 |

## 注意事项

- 无论是否设置 `outputPath`，始终返回 base64 编码的 PNG。
- 使用 `region` 进行裁剪截图，例如仅截取特定 UI 元素区域。

## 示例

全屏：
```json
{}
```

裁剪区域：
```json
{
  "region": { "x": 0, "y": 0, "width": 400, "height": 200 }
}
```
