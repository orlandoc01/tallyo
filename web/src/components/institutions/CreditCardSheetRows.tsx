import { SheetField, SheetStaticRow, SheetToggleRow } from '../common/SheetRows'
import type { CreditCardDraft } from './creditCardDraft'

export type CreditCardSheetSection = 'creditLimit' | 'annualFee' | 'annualFeeDate'

export function CreditCardSheetRows({ current, disabled, draft, onChange, open, toggle }: {
  current: CreditCardDraft
  disabled: boolean
  draft: CreditCardDraft
  onChange: (changes: Partial<CreditCardDraft>) => void
  open: string | null
  toggle: (section: CreditCardSheetSection) => () => void
}) {
  return (
    <>
      <SheetField changed={draft.creditLimit !== current.creditLimit} disabled={disabled} expanded={open === 'creditLimit'} inputMode="decimal" label="Credit limit" onChange={(creditLimit) => onChange({ creditLimit })} onToggle={toggle('creditLimit')} placeholder="Add limit" type="number" value={draft.creditLimit} />
      <SheetField changed={draft.annualFee !== current.annualFee} disabled={disabled} expanded={open === 'annualFee'} inputMode="decimal" label="Annual fee" onChange={(annualFee) => onChange({ annualFee })} onToggle={toggle('annualFee')} placeholder="Add fee" type="number" value={draft.annualFee} />
      <SheetField changed={draft.annualFeeDate !== current.annualFeeDate} disabled={disabled} expanded={open === 'annualFeeDate'} label="Annual fee date" onChange={(annualFeeDate) => onChange({ annualFeeDate })} onToggle={toggle('annualFeeDate')} placeholder="Add date" type="date" value={draft.annualFeeDate} />
      {disabled
        ? <SheetStaticRow label="Business card" value={draft.isBusiness ? 'Yes' : 'No'} />
        : <SheetToggleRow checked={draft.isBusiness} description="Business cards do not count toward Chase 5/24." label="Business card" onChange={(isBusiness) => onChange({ isBusiness })} />}
    </>
  )
}
