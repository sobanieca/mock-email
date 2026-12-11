# body - the HTML of an email in a sandboxed frame, or its text

```js
import { body } from './inbox/body.js'

body({ id, html: true })
body({ id, text: email.text })
```

| Prop   | Values  | Default | Notes                                            |
| ------ | ------- | ------- | ------------------------------------------------ |
| `id`   | string  | -       | The id of the email, for `/api/emails/<id>/html` |
| `html` | boolean | `false` | Show the HTML body in a frame                    |
| `text` | string  | `''`    | The text to show when `html` is false            |

- The frame is sandboxed without scripts, and the server answers the HTML with a policy that loads
  no script. Links open in a new tab.
