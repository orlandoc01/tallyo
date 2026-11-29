import { act, render, renderHook, screen, waitFor } from '@testing-library/react'
import { graphql, HttpResponse } from 'msw'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { createGraphqlClient } from '../graphql/client'
import { llmCategorizationStatus } from '../mocks/handlers'
import { server } from '../mocks/server'
import { captureQuery } from '../test/msw'
import { createProvidersWrapper, TestProviders } from '../test/renderWithProviders'
import { LLM_HEALTH_POLL_MS, useLlmHealth } from './useLlmHealth'

function wrapper(scopes: string[]) {
  return createProvidersWrapper({ withGraphql: true, auth: { scopes } })
}

function settle() {
  return new Promise((resolve) => setTimeout(resolve, 50))
}

// Captures the poll interval instead of faking timers so MSW and waitFor keep running on real timers.
function capturePollInterval() {
  const polls: Array<() => void> = []
  let cleared = 0
  const realSetInterval = window.setInterval
  vi.spyOn(window, 'setInterval').mockImplementation(((handler: () => void, ms?: number) => {
    if (ms !== LLM_HEALTH_POLL_MS) return realSetInterval(handler, ms)
    polls.push(handler)
    return 4242
  }) as typeof window.setInterval)
  const realClearInterval = window.clearInterval
  vi.spyOn(window, 'clearInterval').mockImplementation((id) => {
    if (id === 4242) cleared += 1
    else realClearInterval(id)
  })
  return { polls, get cleared() { return cleared } }
}

function becomeVisible() {
  act(() => { document.dispatchEvent(new Event('visibilitychange')) })
}

function PollProbe() {
  const { hasIssue } = useLlmHealth({ poll: true })
  return <span data-testid="has-issue">{String(hasIssue)}</span>
}

describe('useLlmHealth', () => {
  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('is paused without read:settings and starts no interval', async () => {
    const intervals = capturePollInterval()
    const status = captureQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(false) })
    const { result } = renderHook(() => useLlmHealth({ poll: true }), { wrapper: wrapper(['read:transactions']) })

    await settle()
    expect(status.calls).toBe(0)
    expect(intervals.polls).toEqual([])
    expect(result.current.hasIssue).toBe(false)
  })

  it('reports an issue only when the server says unhealthy', async () => {
    captureQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(false) })
    const { result } = renderHook(() => useLlmHealth(), { wrapper: wrapper(['read:settings']) })

    await waitFor(() => expect(result.current.hasIssue).toBe(true))
  })

  it('treats an errored status query as healthy', async () => {
    let calls = 0
    server.use(graphql.link('/query').query('LlmCategorizationStatus', () => {
      calls += 1
      return HttpResponse.json({ errors: [{ message: 'boom' }] }, { status: 500 })
    }))
    const { result } = renderHook(() => useLlmHealth(), { wrapper: wrapper(['read:settings']) })

    await waitFor(() => expect(calls).toBe(1))
    await settle()
    expect(result.current.hasIssue).toBe(false)
  })

  it('does not poll unless asked to', async () => {
    const intervals = capturePollInterval()
    const status = captureQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(true) })
    renderHook(() => useLlmHealth(), { wrapper: wrapper(['read:settings']) })

    await waitFor(() => expect(status.calls).toBe(1))
    expect(intervals.polls).toEqual([])
  })

  it('polls every minute while the tab is visible and stops on unmount', async () => {
    const intervals = capturePollInterval()
    const status = captureQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(true) })
    const { unmount } = renderHook(() => useLlmHealth({ poll: true }), { wrapper: wrapper(['read:settings']) })

    await waitFor(() => expect(status.calls).toBe(1))
    expect(intervals.polls).toHaveLength(1)
    act(() => intervals.polls[0]())
    await waitFor(() => expect(status.calls).toBe(2))

    vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
    act(() => intervals.polls[0]())
    await settle()
    expect(status.calls).toBe(2)

    unmount()
    expect(intervals.cleared).toBe(1)
  })

  it('refreshes once when the tab becomes visible again', async () => {
    const status = captureQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(true) })
    const { unmount } = renderHook(() => useLlmHealth({ poll: true }), { wrapper: wrapper(['read:settings']) })

    await waitFor(() => expect(status.calls).toBe(1))
    const visibility = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden')
    becomeVisible()
    await settle()
    expect(status.calls).toBe(1)

    visibility.mockReturnValue('visible')
    becomeVisible()
    await waitFor(() => expect(status.calls).toBe(2))

    unmount()
    becomeVisible()
    await settle()
    expect(status.calls).toBe(2)
  })

  it('propagates a polled change to non-polling instances', async () => {
    const intervals = capturePollInterval()
    const status = captureQuery('LlmCategorizationStatus', (calls) => ({ llmCategorizationStatus: llmCategorizationStatus(calls === 1) }))
    const { result } = renderHook(() => ({ poller: useLlmHealth({ poll: true }), reader: useLlmHealth() }), { wrapper: wrapper(['read:settings']) })

    await waitFor(() => expect(status.calls).toBe(1))
    expect(result.current.reader.hasIssue).toBe(false)
    expect(intervals.polls).toHaveLength(1)

    act(() => intervals.polls[0]())
    await waitFor(() => expect(result.current.reader.hasIssue).toBe(true))
    expect(result.current.poller.hasIssue).toBe(true)
  })

  it('clears the interval when read:settings is lost while mounted', async () => {
    const intervals = capturePollInterval()
    const status = captureQuery('LlmCategorizationStatus', { llmCategorizationStatus: llmCategorizationStatus(true) })
    const graphqlClient = createGraphqlClient()
    const ui = (scopes: string[]) => <TestProviders auth={{ scopes }} graphqlClient={graphqlClient}><PollProbe /></TestProviders>
    const { rerender } = render(ui(['read:settings']))

    await waitFor(() => expect(status.calls).toBe(1))
    expect(intervals.polls).toHaveLength(1)

    rerender(ui([]))
    expect(intervals.cleared).toBe(1)
    expect(screen.getByTestId('has-issue')).toHaveTextContent('false')
  })
})
