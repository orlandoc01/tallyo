import type { TaxDeductionGroup } from '../../types/graphql'

export const DEDUCTION_GROUPS = ['STATE_LOCAL_TAX', 'MORTGAGE_INTEREST', 'CHARITABLE_GIFT', 'MEDICAL_EXPENSE', 'OTHER'] as const satisfies readonly TaxDeductionGroup[]

export const DEDUCTION_LABELS: Record<TaxDeductionGroup, string> = {
  STATE_LOCAL_TAX: 'State and local taxes',
  MORTGAGE_INTEREST: 'Mortgage interest',
  CHARITABLE_GIFT: 'Gifts to charity',
  MEDICAL_EXPENSE: 'Medical and dental',
  OTHER: 'Other deductions',
}

export const DEDUCTION_CHIPS: Record<TaxDeductionGroup, string> = {
  STATE_LOCAL_TAX: 'SALT',
  MORTGAGE_INTEREST: 'Mortgage',
  CHARITABLE_GIFT: 'Charity',
  MEDICAL_EXPENSE: 'Medical',
  OTHER: 'Other',
}

export const DEDUCTION_FALLBACK_NAMES: Record<TaxDeductionGroup, string> = {
  STATE_LOCAL_TAX: 'Property and other state and local taxes',
  MORTGAGE_INTEREST: 'Mortgage interest',
  CHARITABLE_GIFT: 'Gifts to charity',
  MEDICAL_EXPENSE: 'Medical and dental',
  OTHER: 'Other deduction',
}
