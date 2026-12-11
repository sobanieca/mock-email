# rawView - the raw message as it arrived, in a read-only text area with Copy all

```js
import { rawView } from './inbox/raw-view.js'

dialog({ title: 'Raw email', open, content: () => rawView(id) })
```

| Argument | Values | Notes                            |
| -------- | ------ | -------------------------------- |
| `id`     | string | The id of the email, or `latest` |

Loads `GET /api/emails/<id>/raw` (text) and shows it in a `textField` with `rows`, with a
`copyButton` "Copy all" under it. Build it in the `content` of a dialog, so it loads again on
each open.
