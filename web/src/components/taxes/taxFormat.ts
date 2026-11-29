import type { FilingStatus, TaxEstimate } from '../../types/graphql'
import { formatCurrency, formatSignedCurrency, maskAmount } from '../../utils/currency'

type CellTone = 'positive' | 'negative' | 'accent'

export const TONE_CLASS: Record<CellTone, string> = { positive: 'text-positive', negative: 'text-negative', accent: 'text-accent' }

export interface LedgerCell {
  value: string
  tone?: CellTone
}

const wholeDollarFormatter = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', maximumFractionDigits: 0 })

export const FILING_STATUS_LABELS: Record<FilingStatus, string> = {
  SINGLE: 'Single',
  MARRIED_FILING_JOINTLY: 'Married filing jointly',
  MARRIED_FILING_SEPARATELY: 'Married filing separately',
  HEAD_OF_HOUSEHOLD: 'Head of household',
}

export const FILING_STATUS_SHORT_LABELS: Record<FilingStatus, string> = {
  SINGLE: 'single',
  MARRIED_FILING_JOINTLY: 'MFJ',
  MARRIED_FILING_SEPARATELY: 'MFS',
  HEAD_OF_HOUSEHOLD: 'HoH',
}

export const FILING_STATUSES = ['SINGLE', 'MARRIED_FILING_JOINTLY', 'MARRIED_FILING_SEPARATELY', 'HEAD_OF_HOUSEHOLD'] as const satisfies readonly FilingStatus[]

export function isMarried(filingStatus: FilingStatus) {
  return filingStatus === 'MARRIED_FILING_JOINTLY' || filingStatus === 'MARRIED_FILING_SEPARATELY'
}

function withinCent(amount: number) {
  return Math.abs(amount) < 0.005
}

export function money(amount: number): LedgerCell {
  return { value: formatSignedCurrency(withinCent(amount) ? 0 : amount) }
}

export function wholeDollars(amount: number) {
  const rounded = Math.round(amount)
  return `${rounded < 0 ? '-' : ''}${wholeDollarFormatter.format(Math.abs(rounded))}`
}

export function owedCell(amount: number): LedgerCell {
  if (withinCent(amount)) return { value: formatCurrency(0) }
  return amount > 0 ? { value: formatCurrency(amount), tone: 'negative' } : { value: `(${formatCurrency(amount)})`, tone: 'positive' }
}

export function percent(rate: number, digits?: number) {
  const scaled = rate * 100
  return `${digits === undefined ? Number(scaled.toFixed(2)) : scaled.toFixed(digits)}%`
}

export function taxCaption({ profile }: Pick<TaxEstimate, 'profile'>) {
  const filing = `${FILING_STATUS_LABELS[profile.filingStatus]}${profile.partner ? ` with ${profile.partner.name}` : ''}`
  return `Year to date · ${profile.owner.name} · ${filing} · ${profile.residentState}`
}

export function parseAmount(raw: string) {
  const stripped = raw.replace(/[$,%\s]/g, '')
  const value = Number(stripped)
  return stripped === '' || !Number.isFinite(value) ? null : value
}

export function maskMoneyText(text: string, masked: boolean) {
  return masked && text.includes('$') ? maskAmount(text) : text
}
