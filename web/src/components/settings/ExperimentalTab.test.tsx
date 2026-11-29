import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { graphql, HttpResponse } from 'msw'
import { describe, expect, it, vi } from 'vitest'

import { configuration } from '../../mocks/handlers'
import { server } from '../../mocks/server'
import { renderWithProviders } from '../../test/renderWithProviders'
import type { ExperimentalConfigurationInput, UpdateConfigurationInput } from '../../types/graphql'
import { ExperimentalTab } from './ExperimentalTab'

const api = graphql.link('/query')

function stubServer(stored: ExperimentalConfigurationInput = { taxes: false, creditCardsExtended: false }) {
  const inputs: UpdateConfigurationInput[] = []
  const current = () => ({ ...configuration, experimental: { __typename: 'ExperimentalConfiguration', ...stored } })
  server.use(
    api.query('Configuration', () => HttpResponse.json({ data: { configuration: current() } })),
    api.mutation<Record<string, unknown>, { input: UpdateConfigurationInput }>('UpdateConfiguration', ({ variables }) => {
      inputs.push(variables.input)
      stored = variables.input.experimental ?? stored
      return HttpResponse.json({ data: { updateConfiguration: { __typename: 'UpdateConfigurationPayload', configuration: current() } } })
    }),
  )
  return inputs
}

function renderTab(scopes = ['read:settings', 'write:settings'], refreshGeneralConfiguration = vi.fn(async () => undefined)) {
  renderWithProviders(<ExperimentalTab />, { auth: { scopes, refreshGeneralConfiguration }, withGraphql: true })
  return refreshGeneralConfiguration
}

// The card unmounts during the post-save refetch, so the Save button alone going away does not mean the form is back.
async function waitForCleanForm() {
  await waitFor(() => {
    expect(screen.getByRole('switch', { name: 'Tax projections' })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'save' })).not.toBeInTheDocument()
  })
}

describe('ExperimentalTab', () => {
  it('warns that the features are in development and explains each flag', async () => {
    stubServer({ taxes: true, creditCardsExtended: false })
    renderTab()

    expect(screen.getByText('These features are in development and their APIs may introduce breaking changes.')).toBeInTheDocument()
    expect(await screen.findByRole('switch', { name: 'Tax projections' })).toHaveAttribute('aria-checked', 'true')
    expect(screen.getByRole('switch', { name: 'Credit card details' })).toHaveAttribute('aria-checked', 'false')
    expect(screen.getByText(/Adds the Taxes page and the tax MCP tools\./)).toBeInTheDocument()
    expect(screen.getByText(/plus the card statistics MCP tool\./)).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'save' })).not.toBeInTheDocument()
  })

  it('disables the toggles without write:settings', async () => {
    stubServer()
    renderTab(['read:settings'])

    expect(await screen.findByRole('switch', { name: 'Tax projections' })).toBeDisabled()
    expect(screen.getByRole('switch', { name: 'Credit card details' })).toBeDisabled()
  })

  it('reseeds the form after a save so the next save sends the other flag as saved', async () => {
    const user = userEvent.setup()
    const inputs = stubServer()
    const refreshGeneralConfiguration = renderTab()

    await user.click(await screen.findByRole('switch', { name: 'Tax projections' }))
    await user.click(screen.getByRole('button', { name: 'save' }))

    await waitFor(() => expect(inputs).toEqual([{ experimental: { taxes: true, creditCardsExtended: false } }]))
    await waitForCleanForm()
    expect(screen.getByRole('switch', { name: 'Tax projections' })).toHaveAttribute('aria-checked', 'true')
    await waitFor(() => expect(refreshGeneralConfiguration).toHaveBeenCalledTimes(1))

    await user.click(screen.getByRole('switch', { name: 'Credit card details' }))
    await user.click(screen.getByRole('button', { name: 'save' }))

    await waitFor(() => expect(inputs).toHaveLength(2))
    expect(inputs[1]).toEqual({ experimental: { taxes: true, creditCardsExtended: true } })
  })

  it('still shows a successful save when the follow-up flags refresh fails', async () => {
    const user = userEvent.setup()
    const unhandled = vi.fn()
    process.on('unhandledRejection', unhandled)
    stubServer()
    const refreshGeneralConfiguration = renderTab(undefined, vi.fn(async () => { throw new Error('refresh failed') }))

    await user.click(await screen.findByRole('switch', { name: 'Tax projections' }))
    await user.click(screen.getByRole('button', { name: 'save' }))

    await waitFor(() => expect(refreshGeneralConfiguration).toHaveBeenCalledTimes(1))
    await waitForCleanForm()
    expect(screen.getByRole('switch', { name: 'Tax projections' })).toHaveAttribute('aria-checked', 'true')
    expect(screen.queryByText('refresh failed')).not.toBeInTheDocument()
    await new Promise((resolve) => setTimeout(resolve, 20))
    process.off('unhandledRejection', unhandled)
    expect(unhandled).not.toHaveBeenCalled()
  })

  it('keeps the navigation flags untouched when the save fails', async () => {
    const user = userEvent.setup()
    stubServer()
    server.use(api.mutation('UpdateConfiguration', () => HttpResponse.json({ errors: [{ message: 'experimental configuration is not implemented yet' }] })))
    const refreshGeneralConfiguration = renderTab()

    await user.click(await screen.findByRole('switch', { name: 'Tax projections' }))
    await user.click(screen.getByRole('button', { name: 'save' }))

    expect(await screen.findByText(/experimental configuration is not implemented yet/)).toBeInTheDocument()
    expect(refreshGeneralConfiguration).not.toHaveBeenCalled()
  })
})
