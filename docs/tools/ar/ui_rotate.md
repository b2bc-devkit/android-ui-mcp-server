# ui_rotate

تدوير شاشة الجهاز.

## الوصف

يضبط اتجاه الشاشة إلى الوضع العمودي، أو الأفقي، أو وضع الدوران التلقائي.

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| orientation | string | ✓ | `portrait` أو `landscape` أو `portrait_reverse` أو `landscape_reverse` أو `auto` |
| serial | string | | الرقم التسلسلي الاختياري للجهاز |

## أمثلة

```json
{ "orientation": "landscape" }
```

```json
{ "orientation": "portrait" }
```

```json
{ "orientation": "auto" }
```
