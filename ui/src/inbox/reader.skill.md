# reader - one email: its fields, its HTML and text bodies, Raw and Delete

```js
import { reader } from './inbox/reader.js'

reader('1797001002120-0001')
```

| Argument | Values           | Notes                         |
| -------- | ---------------- | ----------------------------- |
| `id`     | the id of a mail | As `GET /api/emails` lists it |

Needs the `mockemail.api` client and the `mockemail.emails` and `mockemail.selected` states of
`inbox`. It loads `GET /api/emails/<id>` and shows From, To, Cc, Bcc (the envelope recipients no
header names), Reply-To, the time it arrived and the attachments. With an HTML body it shows tabs
HTML and Text, else the text. Raw opens a dialog with `rawView(id)`; Delete removes the email and
closes it, so no other email is marked read without being picked.

- A 404 (the email is gone) renders the error state of the component, not a toast.
