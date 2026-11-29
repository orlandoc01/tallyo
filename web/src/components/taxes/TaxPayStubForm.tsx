import { useState, type FormEvent } from 'react'
import { useSaveAction } from '../../hooks/useSaveAction'
import type { CreateTaxPayStubInput } from '../../types/graphql'
import { Card, FormError, TextField } from '../common/FormControls'
import { escapeCancels } from './escapeCancels'
import { TaxFormActions } from './TaxFormActions'
import { parseAmount } from './taxFormat'
import type { MutationPromise } from './taxLedgerRows'

const FIELDS = ['medicareWages', 'federalWithheld', 'stateWithheld', 'hsaContributions'] as const
type Field = (typeof FIELDS)[number]
type PayStubFormValues = Pick<CreateTaxPayStubInput, 'employer' | Field>
const EMPTY: Record<Field, string> = { medicareWages: '', federalWithheld: '', stateWithheld: '', hsaContributions: '' }

function fieldLabels(code: string): Record<Field, string> {
  return {
    medicareWages: 'Medicare wages (Box 5)',
    federalWithheld: 'Federal withheld (Box 2)',
    stateWithheld: `${code} withheld (Box 17)`,
    hsaContributions: 'HSA contributions (optional)',
  }
}

function nonNegative(raw: string) {
  const amount = parseAmount(raw)
  return amount !== null && amount >= 0 ? amount : null
}

function formValues(employer: string, raw: Record<Field, string>): PayStubFormValues | null {
  const name = employer.trim()
  const medicareWages = nonNegative(raw.medicareWages)
  const federalWithheld = nonNegative(raw.federalWithheld)
  const stateWithheld = nonNegative(raw.stateWithheld)
  const hsaContributions = raw.hsaContributions.trim() === '' ? undefined : nonNegative(raw.hsaContributions)
  if (!name || medicareWages === null || federalWithheld === null || stateWithheld === null || hsaContributions === null) return null
  return { employer: name, medicareWages, federalWithheld, stateWithheld, ...(hsaContributions === undefined ? {} : { hsaContributions }) }
}

export function TaxPayStubForm({ code, onDone, onSubmit }: {
  code: string
  onDone: () => void
  onSubmit: (values: PayStubFormValues) => MutationPromise
}) {
  const labels = fieldLabels(code)
  const [employer, setEmployer] = useState('')
  const [raw, setRaw] = useState<Record<Field, string>>(EMPTY)
  const { error, save, saving } = useSaveAction()
  const values = formValues(employer, raw)

  function submit(event: FormEvent) {
    event.preventDefault()
    if (!values || saving) return
    void save(() => onSubmit(values), onDone)
  }

  return (
    <Card as="form" className="col-span-full grid gap-3 border-border-emph p-4" onKeyDown={escapeCancels(onDone)} onSubmit={submit}>
      <h2 className="text-base font-semibold text-text-1">New pay stub</h2>
      <TextField autoFocus label="Employer" onChange={setEmployer} value={employer} />
      <div className="grid grid-cols-[repeat(auto-fit,minmax(140px,1fr))] gap-3">
        {FIELDS.map((key) => (
          <TextField inputMode="decimal" key={key} label={labels[key]} onChange={(value) => setRaw((current) => ({ ...current, [key]: value }))} placeholder="0.00" value={raw[key]} />
        ))}
      </div>
      {error ? <FormError>{error}</FormError> : null}
      <TaxFormActions error={null} hint="SS and Medicare tax are computed from wages" onCancel={onDone} saving={saving} valid={values !== null} />
    </Card>
  )
}
