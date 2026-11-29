import { useMemo } from 'react'
import { useAmountsHidden } from './amountVisibilityParam'
import { numberParam, readParams, stringParam } from './urlParams'
import { useParamSetters } from './useReportFilterParamCore'
import { useSearchParamWriters } from './useSearchParamWriters'

const TAXES_PARAMS = {
  ownerId: stringParam('owner_id'),
  year: numberParam('year'),
}

export function taxYearOptions() {
  const current = new Date().getFullYear()
  return [current, current - 1, current - 2]
}

export function useTaxesParams(owners: ReadonlyArray<{ id: string }>) {
  const { searchParams, pushParams, replaceParams } = useSearchParamWriters()
  const { ownerId, year } = useMemo(() => readParams(TAXES_PARAMS, searchParams), [searchParams])
  const years = useMemo(() => taxYearOptions(), [])
  const { setOwnerId, setYear } = useParamSetters(TAXES_PARAMS, pushParams, replaceParams)
  const { amountsHidden, toggleAmountsHidden } = useAmountsHidden(searchParams, pushParams)
  const knownOwner = owners.some((owner) => owner.id === ownerId)
  return {
    ownerId: knownOwner && ownerId ? ownerId : owners[0]?.id,
    year: year !== null && year !== undefined && years.includes(year) ? year : years[0],
    years,
    amountsHidden,
    setOwnerId,
    setYear,
    toggleAmountsHidden,
  }
}
