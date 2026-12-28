import { useState, type FormEvent } from 'react'
import { useSaveAction } from '../../hooks/useSaveAction'
import { SelectField, TextField } from '../common/FormControls'
import { escapeCancels } from './escapeCancels'
import { TaxFormActions } from './TaxFormActions'
import { parseAmount } from './taxFormat'
import type { InlineField, InlineFormSpec, InlineFormValues } from './taxLedgerRows'

function parseValues(fields: InlineField[], raw: Record<string, string>): InlineFormValues | null {
  const values: InlineFormValues = { text: {}, amount: {} }
  for (const field of fields) {
    const value = raw[field.key]?.trim() ?? ''
    if (field.kind !== 'amount') {
      if (!value && !field.optional) return null
      values.text[field.key] = value
    } else {
      const amount = parseAmount(value)
      if (amount !== null && field.min !== undefined && amount < field.min) return null
      if (amount !== null) values.amount[field.key] = amount
      else if (value || !field.optional) return null
    }
  }
  return values
}

export function TaxLedgerForm({ columnCount, columns, form, gridTemplate, hidden = false, onDone }: {
  columnCount: number
  columns: string[]
  form: InlineFormSpec
  gridTemplate: string
  hidden?: boolean
  onDone: () => void
}) {
  const [raw, setRaw] = useState<Record<string, string>>(() => Object.fromEntries(form.fields.map((field) => [field.key, field.kind === 'select' ? field.options[0].value : ''])))
  const { error, save, saving } = useSaveAction()
  const parsed = parseValues(form.fields, raw)
  const textFields = form.fields.filter((field) => field.kind !== 'amount')
  const columnOf = (field: InlineField) => field.column === undefined ? -1 : columns.indexOf(field.column)
  const amountFields = form.fields.filter((field) => field.kind === 'amount')
  const columnFields = amountFields.filter((field) => columnOf(field) >= 0)
  const detailFields = amountFields.filter((field) => columnOf(field) < 0)

  function submit(event: FormEvent) {
    event.preventDefault()
    if (!parsed || saving) return
    void save(() => form.onSubmit(parsed), onDone)
  }

  const setValue = (field: InlineField) => (value: string) => setRaw((current) => ({ ...current, [field.key]: value }))

  const input = (field: InlineField, autoFocus = false, hideLabel = true) => field.kind === 'select' ? (
    <SelectField autoFocus={autoFocus} className="shrink-0" hideLabel={hideLabel} key={field.key} label={field.label} onChange={setValue(field)} options={field.options} value={raw[field.key]} variant="inline" />
  ) : (
    <TextField
      autoFocus={autoFocus}
      controlClassName={field.kind === 'amount' ? 'text-right' : undefined}
      hideLabel={hideLabel}
      inputMode={field.kind === 'amount' ? 'decimal' : undefined}
      key={field.key}
      label={field.label}
      onChange={setValue(field)}
      placeholder={field.placeholder ?? field.label}
      value={raw[field.key]}
      variant="inline"
    />
  )

  return (
    <form className="grid gap-3 border-t border-border bg-surface-alt px-4 py-1.5" hidden={hidden} onKeyDown={escapeCancels(onDone)} onSubmit={submit} style={{ gridTemplateColumns: gridTemplate }}>
      <div className="flex min-w-0 gap-2">{textFields.map((field, index) => input(field, index === 0))}</div>
      {Array.from({ length: columnCount }, (_, column) => {
        const field = columnFields.find((candidate) => columnOf(candidate) === column)
        return field ? input(field) : <span key={column} />
      })}
      <span />
      {detailFields.length ? <div className="col-span-full flex flex-wrap gap-3">{detailFields.map((field) => <div className="w-[180px]" key={field.key}>{input(field, false, false)}</div>)}</div> : null}
      <div className="col-span-full">
        <TaxFormActions error={error} hint={form.hint} onCancel={onDone} saving={saving} valid={parsed !== null} />
      </div>
    </form>
  )
}
