import { component, interval } from 'imp'
import { div } from 'imp/html'
import { useHttpClient } from 'imp/http'
import { luCheckCheck, luInbox, luMail, luMailOpen, luTrash2 } from 'imp/icons'
import { computed, initState } from 'imp/state'
import { button, heading, icon, text } from 'imp/std'
import { list } from 'imp/std/data'
import { emptyState } from 'imp/std/display'
import { flex, splitPane, stack } from 'imp/std/layout'
import { reader } from './reader.js'

const time = (iso) =>
  new Date(iso).toLocaleString(undefined, { dateStyle: 'short', timeStyle: 'medium' })

const tagOf = (email, selectedId, readIds) => {
  if (email.id === selectedId) return { tag: { text: 'Open', color: 'gray' } }
  if (!readIds.includes(email.id)) return { tag: { text: 'New', color: 'orange' } }
  return {}
}

const toItem = (email, selectedId, readIds) => ({
  id: email.id,
  title: email.subject || '(no subject)',
  description: `To: ${email.to.join(', ') || '-'} · ${time(email.receivedAt)}`,
  icon: readIds.includes(email.id) ? luMailOpen : luMail,
  ...tagOf(email, selectedId, readIds),
})

// The whole page: the list of the emails on the left, the open one on the right. The list
// follows the server every two seconds while the page is in use. The ids of the emails that were
// opened stay in the browser, so a new email shows as New until it is opened.
export const inbox = component('mock-email-inbox', {
  styles: `
    :host { display: flex; flex: 1; min-block-size: 0; }
    .inbox { display: flex; flex-direction: column; flex: 1; min-block-size: 0; gap: var(--imp-space-3, 0.75rem); }
    .panes {
      flex: 1;
      min-block-size: 0;
      border: 1px solid var(--imp-color-border);
      border-radius: var(--imp-radius-container);
      background: var(--imp-color-surface);
      overflow: hidden;
    }
  `,
  setup: async (self) => {
    const api = useHttpClient(self, 'mockemail.api')
    const [info, loaded] = await Promise.all([api.get('/api/info'), api.get('/api/emails')])
    const emails = initState(self, 'mockemail.emails', loaded.emails)
    const selected = initState(self, 'mockemail.selected', null)
    const share = initState(self, 'mockemail.split', 35)
    const read = initState(self, 'mockemail.read', [], { persist: true })

    const forget = (all) => {
      const ids = all.map((email) => email.id)
      read.set((readIds) => readIds.filter((id) => ids.includes(id)))
    }
    forget(loaded.emails)
    selected.watch(self, (id) => {
      if (id && !read.get().includes(id)) read.set((readIds) => [...readIds, id])
    })

    const refresh = async () => {
      const { emails: latest } = await api.get('/api/emails', { silent: true })
      emails.set(latest)
      forget(latest)
      if (selected.get() && !latest.some((email) => email.id === selected.get())) {
        selected.set(null)
      }
    }
    interval(self, { active: 2_000, idle: 30_000 }, refresh)

    const readAll = () => read.set(emails.get().map((email) => email.id))

    const deleteAll = async () => {
      await api.delete('/api/emails')
      emails.set([])
      selected.set(null)
    }

    const items = computed([emails, selected, read], (all, selectedId, readIds) =>
      all.map((email) => toItem(email, selectedId, readIds)),
    )
    const unread = computed(
      [emails, read],
      (all, readIds) => all.filter((email) => !readIds.includes(email.id)).length,
    )
    const count = computed([emails, unread], (all, unreadCount) => {
      const total = all.length === 1 ? '1 email' : `${all.length} emails`
      return unreadCount ? `${total}, ${unreadCount} new` : total
    })

    return div(
      { class: 'inbox' },
      flex(
        { horizontalAlign: 'justify', verticalAlign: 'center', wrap: true },
        stack(
          { gap: 1 },
          heading({ level: 1 }, 'Inbox'),
          text(
            { tone: 'secondary', size: 'sm' },
            count.text(),
            ` · SMTP localhost:${info.smtpPort} · POST /api/emails · keeps the last ${info.keep}`,
          ),
        ),
        flex(
          { gap: 2 },
          button(
            {
              disabled: computed([unread], (unreadCount) => unreadCount === 0),
              events: { click: readAll },
            },
            icon(luCheckCheck),
            'Read all',
          ),
          button(
            {
              variant: 'danger',
              hold: true,
              disabled: computed([emails], (all) => all.length === 0),
              events: { click: deleteAll },
            },
            icon(luTrash2),
            'Delete all',
          ),
        ),
      ),
      div(
        { class: 'panes' },
        splitPane(
          { label: 'Resize the list of emails', size: share, min: 20, max: 70 },
          list({
            label: 'Emails',
            items,
            empty: {
              icon: luInbox,
              title: 'No emails yet',
              description: `Send one over SMTP to localhost:${info.smtpPort}.`,
            },
            events: { select: (event) => selected.set(event.detail.id) },
          }),
          selected.view((id) =>
            id
              ? reader(id)
              : emptyState({
                  icon: luMail,
                  title: 'No email open',
                  description: 'Pick one in the list.',
                }),
          ),
        ),
      ),
    )
  },
})
