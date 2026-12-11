# inbox - the list of the emails beside the open email, kept up to date by polling

```js
import { inbox } from './inbox/inbox.js'

inbox()
```

Takes no arguments. Needs the `mockemail.api` client of an ancestor. It loads `/api/info` and
`/api/emails`, then polls `/api/emails` every 2 s while the person is active (30 s while idle).

| State                | Holds                                                |
| -------------------- | ---------------------------------------------------- |
| `mockemail.emails`   | the summaries of `GET /api/emails`, the newest first |
| `mockemail.selected` | the id of the open email, or `null`                  |
| `mockemail.split`    | the share of the list in the split, in percent       |
| `mockemail.read`     | the ids of the emails opened, kept in `localStorage` |

- The list shows the subject and the recipients; a select opens the email in `reader(id)`.
- Nothing is open at first. Opening an email marks it read: its icon becomes an open envelope and
  its `New` tag goes. The header counts the new ones.
- `mockemail.read` persists (`imp.state.mockemail.read`) and forgets the ids the server no longer
  lists (deleted, or rotated out past the 100 newest).
- "Read all" marks every listed email read; it is disabled with nothing new.
- When the open email disappears (deleted elsewhere, or rotated out), nothing is open.
- "Delete all" is a `hold` button: it sends `DELETE /api/emails`.
