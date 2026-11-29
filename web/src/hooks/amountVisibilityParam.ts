import { useCallback } from 'react'

const HIDE_AMOUNTS_PARAM = 'hide_amounts'

export function amountVisibilityFromParams(searchParams: URLSearchParams) {
  return searchParams.get(HIDE_AMOUNTS_PARAM) === 'true'
}

export function useAmountsHidden(searchParams: URLSearchParams, pushParams: (updates: Record<string, string | null>) => void) {
  const amountsHidden = amountVisibilityFromParams(searchParams)
  const toggleAmountsHidden = useCallback(() => {
    pushParams({ [HIDE_AMOUNTS_PARAM]: amountsHidden ? null : 'true' })
  }, [amountsHidden, pushParams])
  return { amountsHidden, toggleAmountsHidden }
}
