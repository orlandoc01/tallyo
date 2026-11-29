import clsx from 'clsx'
import { useEffect, useRef, useState } from 'react'
import { useSaveAction } from '../../hooks/useSaveAction'
import { Button } from '../common/Button'
import { Caret } from '../common/Caret'
import { Card, FormError } from '../common/FormControls'
import { OwnerDot } from '../common/OwnerDot'
import { RemoveButton } from '../common/RemoveButton'
import { TaxLedgerForm } from './TaxLedgerForm'
import { LedgerEditLine, LedgerLine, type EditResult } from './TaxLedgerLine'
import { maskMoneyText, TONE_CLASS } from './taxFormat'
import type { InlineFormSpec, LedgerGroupRow, LedgerLineRow, LedgerRow, MutationPromise, StaticLedgerRow } from './taxLedgerRows'
import { useLedgerEdits, type LedgerEditing } from './useLedgerEdits'

export function TaxLedger({ className, columns, editing, gridTemplate, labelColumn, masked = false, owner, rows, subtitle, title, onRemove }: {
  className?: string
  columns: string[]
  gridTemplate: string
  labelColumn: string
  masked?: boolean
  owner?: string
  subtitle?: string
  title?: string
  onRemove?: () => MutationPromise
} & ({ rows: StaticLedgerRow[]; editing?: undefined } | { rows: LedgerRow[]; editing: LedgerEditing })) {
  const [closedGroups, setClosedGroups] = useState<Record<string, boolean>>({})
  const [activeForm, setActiveForm] = useState<string | null>(null)
  const [focusKey, setFocusKey] = useState<string | null>(null)
  const triggers = useRef(new Map<string, HTMLButtonElement | null>())
  const { error: removeError, save: runRemove, saving: removing } = useSaveAction()
  const edits = useLedgerEdits(editing)
  // Ids are reused after a delete, so a removed row's failed draft must not reach its successor.
  const remove = (action: () => MutationPromise, rowKeys: string[]) => () => { if (!removing) void runRemove(action, () => rowKeys.forEach(edits.forgetRemoved)) }
  const closeForm = (key: string) => () => { setActiveForm(null); setFocusKey(key) }
  const trigger = (key: string) => (element: HTMLButtonElement | null) => { triggers.current.set(key, element) }

  useEffect(() => {
    if (!focusKey) return
    triggers.current.get(focusKey)?.focus()
    setFocusKey(null)
  }, [focusKey])

  function toggleGroup(key: string) {
    setClosedGroups((current) => ({ ...current, [key]: !current[key] }))
  }

  function renderForm(key: string, form: InlineFormSpec, hidden = false) {
    return <TaxLedgerForm columnCount={columns.length} columns={columns} form={form} gridTemplate={gridTemplate} hidden={hidden} key={`${key}-form`} onDone={closeForm(key)} />
  }

  function finishEdit(row: LedgerLineRow) {
    return ({ draft, commit, refocus }: EditResult) => {
      setActiveForm(null)
      if (refocus) setFocusKey(row.key)
      if (commit) edits.commit(row, draft, commit, () => reopenIfFocusStayed(row.key))
      else edits.discardDraft(row.key)
    }
  }

  // Reopening autofocuses, so it must not pull focus out of whatever the user moved on to.
  function reopenIfFocusStayed(key: string) {
    const focused = document.activeElement
    if (focused === document.body || focused === triggers.current.get(key)) setActiveForm((current) => current ?? key)
  }

  function startEdit(key: string) {
    edits.clearError(key)
    setActiveForm(key)
  }

  // Masked amounts stay masked: an edit row would show the plain numbers.
  function renderLine(row: LedgerLineRow, hidden = false) {
    if (hidden) return null
    const edit = masked ? undefined : row.edit
    const saving = edits.isLocked(row.key)
    if (edit && !saving && activeForm === row.key) return <LedgerEditLine columns={columns} edit={edit} gridTemplate={gridTemplate} initialDraft={edits.failedDrafts[row.key]} key={`${row.key}-edit`} labelColumn={labelColumn} masked={masked} row={row} onDone={finishEdit(row)} />
    return <LedgerLine gridTemplate={gridTemplate} key={row.key} masked={masked} removing={removing} row={row} saving={saving} triggerRef={trigger(row.key)} onEdit={edit ? () => startEdit(row.key) : undefined} onRemove={row.onRemove ? remove(row.onRemove, [row.key]) : undefined} />
  }

  function renderAdd(key: string, label: string, form: InlineFormSpec, hidden = false) {
    if (activeForm === key) return renderForm(key, form, hidden)
    if (hidden) return null
    return (
      <div className="flex min-h-10 items-center border-t border-border bg-surface-alt px-4 py-1.5" key={key}>
        <Button className="ml-[26px]" onClick={() => setActiveForm(key)} ref={trigger(key)} size="sm" variant="ghost-accent">
          <span aria-hidden className="text-[15px] leading-none">+</span>{label}
        </Button>
      </div>
    )
  }

  // A collapsed group keeps an open add form mounted (hidden) so its draft survives the toggle.
  function renderGroup(row: LedgerGroupRow) {
    const open = !closedGroups[row.key]
    return [
      <div className="grid min-h-10 items-center gap-3 border-t border-border px-4 text-[13px] font-semibold text-text-1" key={row.key} style={{ gridTemplateColumns: gridTemplate }}>
        <button aria-expanded={open} className="flex min-w-0 items-center gap-2 text-left" onClick={() => toggleGroup(row.key)} type="button">
          <Caret open={open} />
          <span className="truncate">{row.label}</span>
        </button>
        <span className={clsx('text-right tabular-nums', row.total.tone && TONE_CLASS[row.total.tone])}>{maskMoneyText(row.total.value, masked)}</span>
      </div>,
      ...row.children.map((child) => renderLine(child, !open)),
      ...(row.add ? [renderAdd(`${row.key}-add`, 'Add line item', row.add, !open)] : []),
    ]
  }

  function renderRow(row: LedgerRow) {
    switch (row.kind) {
      case 'line': return renderLine(row)
      case 'heading': return <div className="flex h-8 items-center bg-surface-alt px-4 text-[11px] uppercase tracking-[0.6px] text-text-muted" key={row.key}>{row.label}</div>
      case 'group': return renderGroup(row)
      case 'add': return renderAdd(row.key, row.label, row.form)
    }
  }

  return (
    <Card className={clsx('min-w-0', className)}>
      {title ? (
        <div className="group flex flex-wrap items-center justify-between gap-3 px-4 pb-3 pt-4">
          <h2 className="flex min-w-0 items-center gap-2 text-base font-semibold text-text-1">
            {owner ? <OwnerDot name={owner} title={owner} /> : null}
            <span className="truncate">{title}</span>
          </h2>
          <span className="flex items-center gap-2 text-xs text-text-muted">
            {subtitle}
            {onRemove ? <RemoveButton disabled={removing} label={`Remove ${title}`} onClick={remove(onRemove, rows.flatMap((row) => row.kind === 'line' ? [row.key] : []))} reveal /> : null}
          </span>
        </div>
      ) : <div className="h-1.5" />}
      {removeError ? <FormError className="mx-4 mb-2" role="alert">{removeError}</FormError> : null}
      <div className="overflow-x-auto">
        <div className="grid gap-3 px-4 pb-2 text-xs text-text-muted" style={{ gridTemplateColumns: gridTemplate }}>
          <span>{labelColumn}</span>
          {columns.map((column) => <span className="text-right" key={column}>{column}</span>)}
          <span />
        </div>
        {rows.flatMap(renderRow)}
      </div>
    </Card>
  )
}
