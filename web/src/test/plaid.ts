import { screen, waitFor } from '@testing-library/react'
import type { UserEvent } from '@testing-library/user-event'
import type { PlaidLinkError, PlaidLinkOptionsWithLinkToken } from 'react-plaid-link'
import { expect, vi } from 'vitest'

const PLAID_SCRIPT_URL = 'https://cdn.plaid.com/link/v2/stable/link-initialize.js'

// Plaid sends null messages that react-plaid-link types as string.
type PlaidExitError = Omit<PlaidLinkError, 'error_message' | 'display_message'> & { error_message: string | null; display_message: string | null }

function fakeHandler(config: PlaidLinkOptionsWithLinkToken) {
  return {
    config,
    open: vi.fn(),
    exit: vi.fn(),
    destroy: vi.fn(),
    emitExit: (error: PlaidExitError | null) => config.onExit?.(error as PlaidLinkError | null, { institution: null, status: null, link_session_id: 'link-session', request_id: 'request' }),
    emitSuccess: () => config.onSuccess('public-token', { institution: { institution_id: 'ins_10', name: 'American Express' }, accounts: [], link_session_id: 'link-session' }),
  }
}

// react-plaid-link treats an existing script tag as loaded, so the real hook runs against this fake window.Plaid.
export function installFakePlaid() {
  const handlers: ReturnType<typeof fakeHandler>[] = []

  if (!document.querySelector(`script[src="${PLAID_SCRIPT_URL}"]`)) {
    const script = document.createElement('script')
    script.src = PLAID_SCRIPT_URL
    document.head.appendChild(script)
  }

  vi.stubGlobal('Plaid', {
    create: (config: PlaidLinkOptionsWithLinkToken) => {
      const handler = fakeHandler(config)
      handlers.push(handler)
      return handler
    },
  })

  return handlers
}

export async function submitPlaidForm(user: UserEvent) {
  await user.click(await screen.findByRole('button', { name: /overflow/i }))
  await screen.findByRole('option', { name: 'sam' })
  await user.selectOptions(screen.getByLabelText(/owner/i), 'sam')
  await user.click(screen.getByRole('button', { name: 'Continue to Plaid' }))
}

export async function openPlaidLink(user: UserEvent, handlers: ReturnType<typeof installFakePlaid>) {
  await submitPlaidForm(user)
  await waitFor(() => expect(handlers[0]?.open).toHaveBeenCalledOnce())
}
