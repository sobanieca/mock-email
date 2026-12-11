import { component } from 'imp'
import { div } from 'imp/html'
import { useHttpClient } from 'imp/http'
import { luFileCode, luMailX, luTrash2 } from 'imp/icons'
import { initState, useState } from 'imp/state'
import { button, heading, icon } from 'imp/std'
import { descriptionList, emptyState } from 'imp/std/display'
import { loader } from 'imp/std/feedback'
import { dialog, flex, tabs } from 'imp/std/layout'
import { body } from './body.js'
import { rawView } from './raw-view.js'

const bare = (address) => (address.match(/<([^>]+)>/)?.[1] ?? address).toLowerCase()

// The recipients of the envelope that no header names: the Bcc of the message.
const hiddenRecipients = (email) => {
  const named = new Set([...email.to, ...email.cc].map(bare))
  return email.envelopeTo.filter((address) => !named.has(bare(address)))
}

const fields = (email) => {
  const bcc = hiddenRecipients(email)
  const date = new Date(email.receivedAt).toLocaleString(undefined, {
    dateStyle: 'medium',
    timeStyle: 'medium',
  })
  return [
    { term: 'From', details: email.from || '-' },
    { term: 'To', details: email.to.join(', ') || '-' },
    email.cc.length && { term: 'Cc', details: email.cc.join(', ') },
    bcc.length && { term: 'Bcc', details: bcc.join(', ') },
    email.replyTo.length && { term: 'Reply-To', details: email.replyTo.join(', ') },
    { term: 'Received', details: date },
    email.attachments.length && {
      term: 'Attachments',
      details: email.attachments.map((file) => `${file.name} (${file.contentType})`).join(', '),
    },
  ].filter(Boolean)
}

// One email: its fields, its body (HTML and text), and the raw message in a dialog.
export const reader = component('mock-email-reader', {
  styles: `
    :host { display: block; --imp-dialog-inline-size: min(60rem, 92vw); }
    .reader { display: flex; flex-direction: column; gap: var(--imp-space-4, 1rem); padding: var(--imp-space-4, 1rem); }
  `,
  loading: () => loader({ label: 'Loading the email' }),
  setup: async (self, id) => {
    const api = useHttpClient(self, 'mockemail.api')
    const email = await api.get(`/api/emails/${id}`, { silent: true })
    const emails = useState(self, 'mockemail.emails')
    const selected = useState(self, 'mockemail.selected')
    const rawOpen = initState(self, 'mockemail.rawOpen', false)

    const remove = async () => {
      await api.delete(`/api/emails/${id}`)
      emails.set((all) => all.filter((other) => other.id !== id))
      selected.set(null)
    }

    return div(
      { class: 'reader' },
      flex(
        { horizontalAlign: 'justify', verticalAlign: 'top', wrap: true },
        heading({ level: 2 }, email.subject || '(no subject)'),
        flex(
          { gap: 2 },
          button({ events: { click: () => rawOpen.set(true) } }, icon(luFileCode), 'Raw'),
          button({ variant: 'danger', events: { click: remove } }, icon(luTrash2), 'Delete'),
        ),
      ),
      descriptionList({ items: fields(email) }),
      email.hasHtml
        ? tabs({
            label: 'Body',
            items: [
              { id: 'html', label: 'HTML', content: body({ id, html: true }) },
              { id: 'text', label: 'Text', content: body({ id, text: email.text }) },
            ],
          })
        : body({ id, text: email.text }),
      dialog({ title: 'Raw email', open: rawOpen, content: () => rawView(id) }),
    )
  },
  error: () =>
    emptyState({
      icon: luMailX,
      title: 'This email is gone',
      description: 'It was deleted, or newer emails pushed it out.',
    }),
})
