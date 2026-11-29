import type { MouseEvent } from 'react'

/** A row-level click handler that leaves clicks on the row's own buttons to those buttons. */
export function outsideButtons(activate: (row: HTMLElement) => void) {
  return (event: MouseEvent<HTMLElement>) => {
    if (!(event.target instanceof Element && event.target.closest('button'))) activate(event.currentTarget)
  }
}
