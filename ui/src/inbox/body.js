import { component } from 'imp'
import { div, el, pre } from 'imp/html'

// The body of an email: its HTML in a sandboxed frame that runs no script, or its text as it is.
export const body = component('mock-email-body', {
  styles: `
    :host { display: block; }
    .frame {
      display: block;
      inline-size: 100%;
      block-size: 65dvb;
      border: 1px solid var(--imp-color-border);
      border-radius: var(--imp-radius-item);
      background: #ffffff;
    }
    .text {
      margin: 0;
      padding: var(--imp-space-3, 0.75rem);
      border: 1px solid var(--imp-color-border);
      border-radius: var(--imp-radius-item);
      background: var(--imp-color-surface-sunken);
      color: var(--imp-color-text);
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 0.875rem;
      white-space: pre-wrap;
      overflow-wrap: anywhere;
    }
  `,
  setup: (self, { id, html = false, text = '' }) =>
    html
      ? el('iframe', {
          class: 'frame',
          title: 'The HTML of the email',
          sandbox: 'allow-popups allow-popups-to-escape-sandbox',
          src: `/api/emails/${id}/html`,
        })
      : div(pre({ class: 'text' }, text || '(no text)')),
})
