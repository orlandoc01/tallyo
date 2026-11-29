import type { Account, CreditCardDetails, CreditCardDetailsInput } from '../../types/graphql'
import { amountToInputValue, parseOptionalAmount } from '../../utils/amount'

export type CreditCardDraft = {
  annualFee: string
  annualFeeDate: string
  creditLimit: string
  isBusiness: boolean
}

export function accountCreditCardDetails(account: Account): CreditCardDetails | null {
  return account.details?.__typename === 'CreditCardDetails' ? account.details : null
}

export function accountCreditCardDraft(account: Account): CreditCardDraft {
  const details = accountCreditCardDetails(account)
  return {
    annualFee: amountToInputValue(details?.annualFee),
    annualFeeDate: details?.annualFeeDate ?? '',
    creditLimit: amountToInputValue(details?.creditLimit),
    isBusiness: details?.isBusiness ?? false,
  }
}

export function creditCardDirty(current: CreditCardDraft, draft: CreditCardDraft) {
  return draft.creditLimit !== current.creditLimit ||
    draft.annualFee !== current.annualFee ||
    draft.annualFeeDate !== current.annualFeeDate ||
    draft.isBusiness !== current.isBusiness
}

function amountValid(value: string) {
  if (!value.trim()) return true
  const parsed = parseOptionalAmount(value)
  return parsed !== undefined && parsed >= 0
}

export function creditCardDraftValid(draft: CreditCardDraft) {
  return amountValid(draft.creditLimit) && amountValid(draft.annualFee)
}

// The input replaces the whole row, so every field is sent (null when unset).
export function buildCreditCardInput(draft: CreditCardDraft): CreditCardDetailsInput {
  return {
    creditLimit: parseOptionalAmount(draft.creditLimit) ?? null,
    annualFee: parseOptionalAmount(draft.annualFee) ?? null,
    annualFeeDate: draft.annualFeeDate || null,
    isBusiness: draft.isBusiness,
  }
}
