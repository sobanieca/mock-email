import { component } from 'imp'
import { initHttpClient } from 'imp/http'
import { router } from 'imp/router'
import { toast } from 'imp/std/feedback'
import { appLogo, shell, themeSelect } from 'imp/std/shell'
import { app } from './app-map.js'
import { inbox } from './inbox/inbox.js'

// The frame: one screen, the inbox. The API is the server that serves this page.
export const root = component('mock-email-root', {
  setup: (self) => {
    initHttpClient(self, 'mockemail.api', {
      headers: { accept: 'application/json' },
      requestId: false,
    })
    return shell(
      {
        map: app,
        logo: appLogo({ label: 'mock-email' }),
        nav: { [app]: { hidden: true } },
        navbarExtras: [themeSelect()],
        breadcrumbs: false,
        maxWidth: 'none',
      },
      toast({ client: 'mockemail.api', message: (error) => error.body?.message ?? error.message }),
      router({ map: app, screens: { [app]: () => inbox() } }),
    )
  },
})
