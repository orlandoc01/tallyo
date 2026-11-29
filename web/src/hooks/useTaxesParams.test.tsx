import { renderHook } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { createProvidersWrapper } from '../test/renderWithProviders'
import { taxYearOptions, useTaxesParams } from './useTaxesParams'

const OWNERS = [{ id: 'owner-1' }, { id: 'owner-2' }]
const [YEAR] = taxYearOptions()

function read(search: string, owners = OWNERS) {
  return renderHook(() => useTaxesParams(owners), { wrapper: createProvidersWrapper({ initialEntries: [`/taxes/summary${search}`] }) }).result.current
}

describe('useTaxesParams', () => {
  it('defaults to the first owner and the current year', () => {
    const params = read('')
    expect(params.ownerId).toBe('owner-1')
    expect(params.year).toBe(YEAR)
    expect(params.years).toEqual([YEAR, YEAR - 1, YEAR - 2])
    expect(params.amountsHidden).toBe(false)
  })

  it('keeps a known owner and a year from the dropdown', () => {
    const params = read(`?owner_id=owner-2&year=${YEAR - 2}&hide_amounts=true`)
    expect(params.ownerId).toBe('owner-2')
    expect(params.year).toBe(YEAR - 2)
    expect(params.amountsHidden).toBe(true)
  })

  it.each(['?owner_id=ghost', '?owner_id='])('falls back to the first owner for %s', (search) => {
    expect(read(search).ownerId).toBe('owner-1')
  })

  it.each(['?year=', '?year=abc', '?year=1999', `?year=${YEAR + 1}`])('falls back to the current year for %s', (search) => {
    expect(read(search).year).toBe(YEAR)
  })

  it('has no owner before the owner list loads', () => {
    expect(read('?owner_id=owner-2', []).ownerId).toBeUndefined()
  })
})
