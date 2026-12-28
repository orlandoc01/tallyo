import { describe, expect, it } from 'vitest'
import { maskMoneyText, money, owedCell, parseAmount, percent, taxCaption, wholeDollars } from './taxFormat'

describe('taxFormat', () => {
  it('rounds sub-cent amounts to a plain $0.00', () => {
    expect(money(-0.004).value).toBe('$0.00')
    expect(money(0.004).value).toBe('$0.00')
    expect(money(-0.005).value).toBe('-$0.01')
    expect(money(-12.5).value).toBe('-$12.50')
  })

  it('formats owed cells in accounting style with a neutral zero', () => {
    expect(owedCell(-0.004)).toEqual({ value: '$0.00' })
    expect(owedCell(12)).toEqual({ value: '$12.00', tone: 'negative' })
    expect(owedCell(-12)).toEqual({ value: '($12.00)', tone: 'positive' })
  })

  it('formats whole dollars, percents and masked text', () => {
    expect(wholeDollars(-2999.6)).toBe('-$3,000')
    expect(percent(0.0145)).toBe('1.45%')
    expect(percent(0.1728, 1)).toBe('17.3%')
    expect(maskMoneyText('Box 2, 2 employers', true)).toBe('Box 2, 2 employers')
    expect(maskMoneyText('$1,234 gross', true)).toBe('$•,••• gross')
    expect(maskMoneyText('$1,234 gross', false)).toBe('$1,234 gross')
  })

  it('parses amounts after stripping $ , % and whitespace, and rejects blank or non-numeric input', () => {
    expect(parseAmount(' $12,345.67 ')).toBe(12345.67)
    expect(parseAmount('100%')).toBe(100)
    expect(parseAmount('-12.5')).toBe(-12.5)
    expect(parseAmount('  ')).toBeNull()
    expect(parseAmount('$')).toBeNull()
    expect(parseAmount('12abc')).toBeNull()
  })

  it('names the filing partner in the caption only when there is one', () => {
    const owner = { __typename: 'Owner' as const, id: 'owner-1', name: 'alex' }
    const profile = { __typename: 'TaxProfile' as const, id: 'p', owner, year: 2026, filingStatus: 'MARRIED_FILING_SEPARATELY' as const, residentState: 'CA', partner: null, deductionMethod: 'STANDARD' as const, updatedAt: '' }
    expect(taxCaption({ profile })).toBe('Year to date · alex · Married filing separately · CA')
    expect(taxCaption({ profile: { ...profile, partner: { ...owner, id: 'owner-2', name: 'sam' } } })).toBe('Year to date · alex · Married filing separately with sam · CA')
  })
})
