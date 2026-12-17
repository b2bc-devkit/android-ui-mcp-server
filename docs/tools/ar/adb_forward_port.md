# adb_forward_port

إدارة توجيه منافذ ADB بين الجهاز المضيف وجهاز Android.

## الوصف

توجيه منفذ TCP محلي على الجهاز المضيف إلى منفذ أو مقبس مجرد على الجهاز. يدعم أيضًا التوجيه العكسي (الجهاز ← المضيف) وسرد أو إزالة التوجيهات الموجودة.

### الإجراءات

| الإجراء | الوصف |
|--------|-------------|
| `add` | توجيه `host tcp:<localPort>` ← `device <remote>` |
| `remove` | إزالة قاعدة توجيه لـ `localPort` |
| `list` | سرد جميع توجيهات المنافذ النشطة |

## المعاملات

| المعامل | النوع | مطلوب | الوصف |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`، `remove`، أو `list` |
| localPort | number | (add/remove) | منفذ TCP على جانب المضيف |
| remote | string | (add) | هدف الجهاز، مثل `tcp:8080` أو `localabstract:my_socket` |
| serial | string | | الرقم التسلسلي الاختياري للجهاز |

## أمثلة

```json
{ "action": "add", "localPort": 8080, "remote": "tcp:8080" }
```

```json
{ "action": "list" }
```

```json
{ "action": "remove", "localPort": 8080 }
```
