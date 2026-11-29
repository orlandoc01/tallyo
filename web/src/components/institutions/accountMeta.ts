import type { Account, CreditCardDetails } from '../../types/graphql'
import { formatCurrency } from '../../utils/currency'
import { formatDatetimeAsLocalDate, formatDisplayDate } from '../../utils/dates'
import type { SheetKeyValue } from '../common/SheetHero'
import { accountCreditCardDetails } from './creditCardDraft'

function formatAnnualFee(fee: number, date: CreditCardDetails['annualFeeDate']) {
  return date ? `${formatCurrency(fee)} on ${formatDisplayDate(date)}` : formatCurrency(fee)
}

export function accountMetaRows(account: Account, institution: string, showCardDetails: boolean): SheetKeyValue[] {
  const card = showCardDetails ? accountCreditCardDetails(account) : null
  return [
    ...(account.typeLocked ? [] : [{ k: 'Institution', v: institution }]),
    ...(account.openedAt ? [{ k: 'Opened', v: formatDisplayDate(account.openedAt) }] : []),
    ...(card?.creditLimit != null ? [{ k: 'Limit', v: formatCurrency(card.creditLimit) }] : []),
    ...(card?.annualFee != null ? [{ k: 'Annual fee', v: formatAnnualFee(card.annualFee, card.annualFeeDate) }] : []),
    { k: 'Created', v: formatDatetimeAsLocalDate(account.createdAt) },
    { k: 'Updated', v: formatDatetimeAsLocalDate(account.updatedAt) },
  ]
}
