# root - the frame of mock-email: the shell, the API client and the one screen

```js
import { root } from './app.js'

mount('#app', root())
```

Takes no arguments. It initializes the `mockemail.api` HTTP client (same origin: the mock-email
server serves this page and the API) and renders `shell` with the theme picker, the `toast` of the
client and a router whose only screen is `inbox()`.

- The map has no nodes: the root binds the inbox and is hidden from the nav.
- A failed call shows a toast with `error.body.message`; calls that a screen handles itself pass
  `silent: true`.
