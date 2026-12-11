import { component } from 'imp'
import { useHttpClient } from 'imp/http'
import { copyButton } from 'imp/std'
import { loader } from 'imp/std/feedback'
import { textField } from 'imp/std/inputs'
import { flex, stack } from 'imp/std/layout'

// The raw message as it arrived, in a text area, with a button that copies all of it.
export const rawView = component('mock-email-raw-view', {
  loading: () => loader({ label: 'Loading the raw email' }),
  setup: async (self, id) => {
    const raw = await useHttpClient(self, 'mockemail.api').get(`/api/emails/${id}/raw`, {
      headers: { accept: 'text/plain' },
    })
    return stack(
      { gap: 3 },
      textField({ value: raw, ariaLabel: 'Raw email', rows: 16, readonly: true }),
      flex({ horizontalAlign: 'end' }, copyButton({ value: raw, variant: 'primary' }, 'Copy all')),
    )
  },
})
