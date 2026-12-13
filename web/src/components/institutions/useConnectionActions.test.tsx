import { act, renderHook, waitFor } from '@testing-library/react'
import { graphql, HttpResponse } from 'msw'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { connections, plaidItems } from '../../mocks/fixtures'
import { server } from '../../mocks/server'
import { deferred } from '../../test/msw'
import { installFakePlaid } from '../../test/plaid'
import { createProvidersWrapper } from '../../test/renderWithProviders'
import { useConnectionActions } from './useConnectionActions'

describe('useConnectionActions', () => {
  let handlers: ReturnType<typeof installFakePlaid>

  beforeEach(() => {
    handlers = installFakePlaid()
  })

  afterEach(() => {
    vi.unstubAllGlobals()
  })

  function renderConnectionActions() {
    return renderHook(() => useConnectionActions(connections), { wrapper: createProvidersWrapper({ withGraphql: true }) }).result
  }

  it('clears a leftover Plaid exit error when a connection is deleted', async () => {
    const actions = renderConnectionActions()
    act(() => actions.current.handleUpdateLogin(plaidItems[0]))
    await waitFor(() => expect(handlers[0]?.open).toHaveBeenCalledOnce())
    act(() => handlers[0].emitExit({ error_type: 'ITEM_ERROR', error_code: 'INVALID_CREDENTIALS', error_message: 'the credentials were rejected', display_message: 'The provided credentials were not correct.' }))
    expect(actions.current.linkError).toBe('The provided credentials were not correct.')

    await act(() => actions.current.handleDeleteConnection(connections[0]))

    expect(actions.current.linkError).toBeNull()
    expect(actions.current.message).toBe('Connection deleted.')
  })

  it('keeps a login update whose link token is still being created when a disconnect starts', async () => {
    const createUpdateLinkToken = deferred()
    server.use(
      graphql.link('/query').mutation('CreateUpdateLinkToken', async () => {
        await createUpdateLinkToken.wait()
        return HttpResponse.json({ data: { createUpdateLinkToken: { __typename: 'CreateLinkTokenPayload', linkToken: 'link-update-token', expiration: '2026-05-21T12:00:00Z' } } })
      }),
    )
    const actions = renderConnectionActions()
    act(() => actions.current.handleUpdateLogin(plaidItems[0]))

    await act(() => actions.current.handleConnectionActiveChange(connections[1], false))
    expect(actions.current.message).toMatch(/disconnected\.$/)

    createUpdateLinkToken.resolve()
    await waitFor(() => expect(handlers[0]?.open).toHaveBeenCalledOnce())
  })
})
