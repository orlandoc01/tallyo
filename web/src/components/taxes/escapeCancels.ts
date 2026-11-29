import type { KeyboardEvent } from 'react'

export function escapeCancels(onCancel: () => void) {
  return (event: KeyboardEvent) => {
    if (event.key === 'Escape') onCancel()
  }
}
