# ui_press_key

إرسال حدث مفتاح إلى جهاز Android.

## الوصف

يُرسل حدث `KEYCODE_*` عبر `adb shell input keyevent`. يدعم المفاتيح المسماة (مثل `home`، `back`، `enter`، `volume_up`) وأكواد المفاتيح الرقمية المباشرة.

### أسماء المفاتيح الشائعة

| المفتاح | الوصف |
|-----|-------------|
| `home` | زر الرئيسية (KEYCODE_HOME) |
| `back` | زر الرجوع (KEYCODE_BACK) |
| `enter` | مفتاح Enter |
| `space` | مفتاح المسافة |
| `delete` / `backspace` | حذف/مسافة للخلف |
| `volume_up` / `volume_down` | مفاتيح الصوت |
| `power` | زر الطاقة |
| `dpad_up/down/left/right` | تنقل D-pad |
| `copy` / `paste` / `cut` | اختصارات الحافظة |
| `screenshot` | مفتاح لقطة الشاشة |
| `app_switch` | مفتاح التطبيقات الأخيرة |
| `escape` | مفتاح Escape |

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| key | string | ✓ | اسم المفتاح (انظر الجدول) أو كود مفتاح Android رقمي |
| serial | string | | الرقم التسلسلي الاختياري للجهاز |

## أمثلة

```json
{ "key": "home" }
```

```json
{ "key": "enter" }
```

```json
{ "key": "volume_up" }
```
