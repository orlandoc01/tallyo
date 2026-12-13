import { act } from '@testing-library/react'
import { vi } from 'vitest'

type ViewportListener = (event: { matches: boolean }) => void

const MOBILE_QUERY = '(max-width: 1023px)'

// Desktop-width matchMedia whose resizeToMobile() fires the breakpoint listeners. Undo with vi.unstubAllGlobals().
export function stubViewport() {
  const viewport = { isMobile: false, listeners: new Set<ViewportListener>() }

  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: query === MOBILE_QUERY && viewport.isMobile,
    media: query,
    addEventListener: (_type: string, listener: ViewportListener) => { if (query === MOBILE_QUERY) viewport.listeners.add(listener) },
    removeEventListener: (_type: string, listener: ViewportListener) => { viewport.listeners.delete(listener) },
  }))

  return {
    resizeToMobile() {
      viewport.isMobile = true
      act(() => viewport.listeners.forEach((listener) => listener({ matches: true })))
    },
  }
}
