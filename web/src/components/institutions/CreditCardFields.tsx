import { CheckboxField, TextField } from '../common/FormControls'
import type { CreditCardDraft } from './creditCardDraft'

export function CreditCardSection({ draft, onChange }: { draft: CreditCardDraft; onChange: (changes: Partial<CreditCardDraft>) => void }) {
  return (
    <fieldset className="space-y-3 rounded-2xl border border-border p-4">
      <legend className="px-1 text-sm font-semibold text-text-1">Card</legend>
      <div className="grid gap-3 lg:grid-cols-2">
        <TextField inputMode="decimal" label="Credit limit" min="0" onChange={(creditLimit) => onChange({ creditLimit })} placeholder="15000" step="0.01" type="number" value={draft.creditLimit} />
        <TextField inputMode="decimal" label="Annual fee" min="0" onChange={(annualFee) => onChange({ annualFee })} placeholder="95" step="0.01" type="number" value={draft.annualFee} />
        <TextField label="Annual fee date" onChange={(annualFeeDate) => onChange({ annualFeeDate })} type="date" value={draft.annualFeeDate} />
      </div>
      <CheckboxField checked={draft.isBusiness} label="Business card" onChange={(isBusiness) => onChange({ isBusiness })} />
    </fieldset>
  )
}
