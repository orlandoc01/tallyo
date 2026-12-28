import clsx from 'clsx'
import { useRef, useState } from 'react'
import { SelectField, TextField } from '../common/FormControls'
import { OwnerDot } from '../common/OwnerDot'
import { RemoveButton } from '../common/RemoveButton'
import { Tag } from '../common/Tag'
import { outsideButtons } from '../common/rowClick'
import { maskMoneyText, parseAmount, TONE_CLASS, type LedgerCell } from './taxFormat'
import type { InlineEditChanges, InlineEditSpec, LedgerLineRow, MutationPromise } from './taxLedgerRows'
import type { EditDraft } from './useLedgerEdits'

function rowClass(row: LedgerLineRow) {
  return clsx('group grid min-h-10 items-center gap-3 border-t px-4 text-[13px]', row.total ? 'border-border-strong font-semibold' : 'border-border', row.indent && 'bg-surface-alt')
}

function labelClass(row: LedgerLineRow) {
  return clsx('truncate', row.muted ? 'text-text-muted' : row.indent && !row.total ? 'text-text-2' : 'text-text-1')
}

function CellText({ cell, masked, muted }: { cell: LedgerCell | null; masked: boolean; muted?: boolean }) {
  return <span className={clsx('text-right tabular-nums', muted && 'text-text-muted', cell?.tone && TONE_CLASS[cell.tone])}>{cell ? maskMoneyText(cell.value, masked) : undefined}</span>
}

function OwnerMark({ owner }: { owner?: string }) {
  return owner ? <OwnerDot name={owner} size={18} title={owner} /> : null
}

export function LedgerLine({ gridTemplate, masked, removing, row, saving = false, triggerRef, onEdit, onRemove }: {
  gridTemplate: string
  masked: boolean
  removing: boolean
  row: LedgerLineRow
  /** The row's last edit is still being saved or refetched: it keeps its edit button for focus but cannot be reopened. */
  saving?: boolean
  triggerRef: (element: HTMLButtonElement | null) => void
  onEdit?: () => void
  onRemove?: () => void
}) {
  const open = onEdit && !saving ? onEdit : undefined
  return (
    <div aria-busy={saving || undefined} className={clsx(rowClass(row), open && 'cursor-pointer hover:bg-raised')} onClick={open ? outsideButtons(open) : undefined} style={{ gridTemplateColumns: gridTemplate }}>
      <div className={clsx('flex min-w-0 items-center gap-2', row.indent && 'pl-[26px]')}>
        {row.chip ? <Tag className="w-[72px] shrink-0 justify-center">{row.chip}</Tag> : null}
        {onEdit ? <button aria-disabled={saving || undefined} aria-label={`Edit ${row.label}`} className={clsx(labelClass(row), 'text-left')} onClick={open} ref={triggerRef} type="button">{row.label}</button> : <span className={labelClass(row)}>{row.muted ? maskMoneyText(row.label, masked) : row.label}</span>}
        <OwnerMark owner={row.owner} />
        {row.note ? <span className="shrink-0 text-[11px] text-text-muted">{row.note}</span> : null}
        {row.tag === 'manual' ? <span className="rounded border border-brand-600/50 bg-brand-600/[0.12] px-[5px] text-[10px] font-semibold uppercase leading-4 tracking-[0.5px] text-accent">manual</span> : null}
      </div>
      {row.cells.map((cell, index) => <CellText cell={cell} key={index} masked={masked} muted={row.muted} />)}
      <div className="flex items-center">
        {onRemove ? <RemoveButton className="-ml-2" disabled={removing} label={`Remove ${row.label}`} onClick={onRemove} reveal /> : null}
      </div>
    </div>
  )
}

function changedAmount(live: string | null, touched: string | undefined) {
  if (live === null || touched === undefined) return undefined
  const amount = parseAmount(touched)
  return amount === null || amount === parseAmount(live) ? undefined : amount
}

function editChanges(edit: InlineEditSpec, draft: EditDraft): InlineEditChanges {
  const name = draft.label?.trim()
  return {
    label: edit.label !== undefined && name && name !== edit.label ? name : undefined,
    select: edit.select && draft.select !== edit.select.value ? draft.select : undefined,
    cells: edit.cells.map((live, index) => changedAmount(live, draft.cells[index])),
  }
}

export interface EditResult {
  draft: EditDraft
  /** Null when the edit was discarded or changed nothing. */
  commit: MutationPromise | null
  refocus: boolean
}

export function LedgerEditLine({ columns, edit, gridTemplate, initialDraft, labelColumn, masked, row, onDone }: {
  columns: string[]
  edit: InlineEditSpec
  gridTemplate: string
  initialDraft?: EditDraft
  labelColumn: string
  masked: boolean
  row: LedgerLineRow
  onDone: (result: EditResult) => void
}) {
  // Untouched fields render and diff against the live data, so a row opened on a stale snapshot corrects itself when the refetch lands.
  const [draft, setDraft] = useState<EditDraft>(initialDraft ?? { cells: [] })
  const finished = useRef(false)
  const labelEditable = edit.label !== undefined
  const firstInput = edit.cells.findIndex((cell) => cell !== null)

  // Enter and Escape unmount the focused input, which can fire a second blur.
  function finish(commit: boolean, refocus: boolean) {
    if (finished.current) return
    finished.current = true
    onDone({ draft, commit: commit ? edit.onCommit(editChanges(edit, draft)) : null, refocus })
  }

  return (
    <div
      className={rowClass(row)}
      onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) finish(true, false) }}
      onKeyDown={(event) => {
        if (event.key !== 'Enter' && event.key !== 'Escape') return
        // Focus returns to the row's edit button; an unprevented Enter would then activate it and reopen the row.
        event.preventDefault()
        finish(event.key === 'Enter', true)
      }}
      style={{ gridTemplateColumns: gridTemplate }}
    >
      <div className={clsx('flex min-w-0 items-center gap-2', row.indent && 'pl-[26px]')}>
        {edit.select ? <SelectField className="shrink-0" hideLabel label={edit.select.label} onChange={(select) => setDraft((current) => ({ ...current, select }))} options={edit.select.options} value={draft.select ?? edit.select.value} variant="inline" /> : null}
        {labelEditable ? <TextField autoFocus className="min-w-0 flex-1" hideLabel label={labelColumn} onChange={(label) => setDraft((current) => ({ ...current, label }))} value={draft.label ?? edit.label} variant="inline" /> : <span className={labelClass(row)}>{row.label}</span>}
        <OwnerMark owner={row.owner} />
      </div>
      {row.cells.map((cell, index) => edit.cells[index] === null ? <CellText cell={cell} key={index} masked={masked} /> : (
        <TextField
          autoFocus={!labelEditable && index === firstInput}
          controlClassName="text-right"
          hideLabel
          inputMode="decimal"
          key={index}
          label={columns[index]}
          onChange={(value) => setDraft((current) => ({ ...current, cells: Object.assign([...current.cells], { [index]: value }) }))}
          value={draft.cells[index] ?? edit.cells[index] ?? ''}
          variant="inline"
        />
      ))}
      <span />
    </div>
  )
}
