import { useEffect, useState } from 'react'

const openLayers: symbol[] = []

/** Escape reaches only the topmost mounted layer; on window so popovers inside it (document listeners) consume the key first. */
export function useModalLayer(onEscape?: () => void) {
  const [id] = useState(() => Symbol('modal-layer'))
  useEffect(() => {
    openLayers.push(id)
    return () => { openLayers.splice(openLayers.indexOf(id), 1) }
  }, [id])
  useEffect(() => {
    if (!onEscape) return
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key !== 'Escape' || event.defaultPrevented || openLayers.at(-1) !== id) return
      event.preventDefault()
      onEscape?.()
    }
    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [id, onEscape])
}
