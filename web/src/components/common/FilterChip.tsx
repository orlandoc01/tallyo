import clsx from 'clsx'
import { ChevronDown } from 'lucide-react'
import { useCallback, useId, useRef, useState, type ReactNode, type Ref } from 'react'
import { useDismiss } from '../../hooks/useDismiss'
import { Button } from './Button'
import { checkboxClass, radioClass, TextField } from './FormControls'

const CHIP_HEIGHT_CLASS = { chip: 'h-[30px]', field: 'h-9 lg:h-8' } as const

function FilterChip({ ariaLabel, autoFocus, fullWidth = false, label, leading, ref, size, summary, open, active, onClick }: {
  ariaLabel?: string
  autoFocus?: boolean
  fullWidth?: boolean
  ref?: Ref<HTMLButtonElement>
  label: ReactNode
  leading?: ReactNode
  size: keyof typeof CHIP_HEIGHT_CLASS
  summary?: ReactNode
  open: boolean
  active: boolean
  onClick: () => void
}) {
  return (
    <button
      aria-expanded={open}
      aria-haspopup="true"
      aria-label={ariaLabel}
      autoFocus={autoFocus}
      className={clsx(
        'items-center gap-1.5 rounded-md border pl-3 pr-2.5 text-[13px] font-medium text-text-1 transition',
        CHIP_HEIGHT_CLASS[size],
        fullWidth ? 'flex w-full justify-between' : 'inline-flex',
        active ? 'border-brand-600 bg-border-strong' : 'border-border-strong bg-raised hover:bg-border-strong',
      )}
      onClick={onClick}
      ref={ref}
      type="button"
    >
      {leading}
      {label}
      {summary ? <span className="text-accent">{summary}</span> : null}
      <ChevronDown aria-hidden className={clsx('h-2.5 w-2.5 text-text-muted transition-transform', open && 'rotate-180')} />
    </button>
  )
}

export function FilterDropdown({ align = 'left', ariaLabel, autoFocus, fullWidth = false, label, leading, size = 'chip', summary, active, width = 220, children, open: controlledOpen, onOpenChange }: {
  align?: 'left' | 'right'
  ariaLabel?: string
  autoFocus?: boolean
  /** Stretch the trigger and the panel to the container, like a form select. */
  fullWidth?: boolean
  label: ReactNode
  leading?: ReactNode
  /** `field` matches the height of a form input beside it. */
  size?: keyof typeof CHIP_HEIGHT_CLASS
  summary?: ReactNode
  active: boolean
  width?: 200 | 220 | 240 | 300 | 320
  children: ReactNode | ((close: () => void) => ReactNode)
  open?: boolean
  onOpenChange?: (open: boolean) => void
}) {
  const [localOpen, setLocalOpen] = useState(false)
  const open = controlledOpen ?? localOpen
  const setOpen = onOpenChange ?? setLocalOpen
  const wrapperRef = useRef<HTMLDivElement>(null)
  const triggerRef = useRef<HTMLButtonElement>(null)
  const close = useCallback(() => {
    // Closing from inside the panel would otherwise drop focus to the body.
    if (wrapperRef.current?.contains(document.activeElement)) triggerRef.current?.focus({ preventScroll: true })
    setOpen(false)
  }, [setOpen])
  useDismiss(open, close, [wrapperRef])

  return (
    <div className="relative" ref={wrapperRef}>
      <FilterChip active={active} ariaLabel={ariaLabel} autoFocus={autoFocus} fullWidth={fullWidth} label={label} leading={leading} onClick={() => setOpen(!open)} open={open} ref={triggerRef} size={size} summary={summary} />
      {open ? (
        <div className={clsx('absolute top-9 z-30 rounded-lg border border-border-strong bg-raised p-2 shadow-dropdown', fullWidth ? 'inset-x-0' : align === 'left' ? 'left-0' : 'right-0')} style={fullWidth ? undefined : { width }}>
          {typeof children === 'function' ? children(close) : children}
        </div>
      ) : null}
    </div>
  )
}

interface FilterOptionRowProps {
  ariaLabel?: string
  count?: number
  indeterminate?: boolean
  label: ReactNode
  leading?: ReactNode
  selected: boolean
  onToggle: () => void
}

export function FilterOptionRow({ ariaLabel, count, indeterminate = false, label, leading, selected, onToggle }: FilterOptionRowProps) {
  return (
    <label className="flex h-[34px] cursor-pointer items-center gap-2 rounded-[5px] px-2 text-[13px] text-text-1 hover:bg-hover">
      <input
        aria-label={ariaLabel}
        checked={selected}
        className={clsx(checkboxClass, 'h-4 w-4')}
        onChange={onToggle}
        ref={(input) => { if (input) input.indeterminate = indeterminate }}
        type="checkbox"
      />
      {leading}
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {count !== undefined ? <span className="text-xs text-text-muted">{count}</span> : null}
    </label>
  )
}

export function FilterGroupRow({ label, ...props }: FilterOptionRowProps) {
  return <FilterOptionRow {...props} label={<span className="text-[11px] font-medium uppercase tracking-[0.6px] text-text-muted">{label}</span>} />
}

export function FilterPresetRow({ hint, label, leading, selected, onSelect }: {
  hint?: string
  label: string
  leading?: ReactNode
  selected: boolean
  onSelect: () => void
}) {
  return (
    <button
      aria-checked={selected}
      className={clsx('flex h-8 w-full items-center justify-between gap-3 rounded-[5px] px-2 text-[13px] text-left', selected ? 'bg-border-strong text-text-1' : 'text-text-2 hover:bg-hover')}
      onClick={onSelect}
      role="radio"
      type="button"
    >
      <span className="flex items-center gap-2">{leading}{label}</span>
      {hint ? <span className="text-xs text-text-muted">{hint}</span> : null}
    </button>
  )
}

export function FilterDateRangeInputs({ dateFrom, dateTo, onChange }: {
  dateFrom?: string
  dateTo?: string
  onChange: (next: { dateFrom?: string; dateTo?: string }) => void
}) {
  return (
    <div className="mt-2 grid grid-cols-2 gap-2 border-t border-border-strong pt-2">
      <TextField ariaLabel="Start date" label="From" onChange={(value) => onChange({ dateFrom: value || undefined, dateTo })} type="date" value={dateFrom ?? ''} />
      <TextField ariaLabel="End date" label="To" onChange={(value) => onChange({ dateFrom, dateTo: value || undefined })} type="date" value={dateTo ?? ''} />
    </div>
  )
}

export function FilterAmountInputs({ exact, max, min, onChange }: {
  exact?: number
  max?: number
  min?: number
  onChange: (next: { exact?: number; max?: number; min?: number }) => void
}) {
  return (
    <div className="space-y-2 px-1 pt-1">
      <div className="grid grid-cols-2 gap-2">
        <NumberField label="Amount min" onChange={(value) => onChange({ exact, max, min: value })} placeholder="Min" value={min} />
        <NumberField label="Amount max" onChange={(value) => onChange({ exact, max: value, min })} placeholder="Max" value={max} />
      </div>
      <NumberField label="Exact amount" onChange={(value) => onChange({ exact: value, max, min })} placeholder="Exact amount" value={exact} />
    </div>
  )
}

function NumberField({ label, onChange, placeholder, value }: { label: string; onChange: (value: number | undefined) => void; placeholder: string; value?: number }) {
  return (
    <TextField
      hideLabel
      label={label}
      onChange={(raw) => {
        const parsed = Number(raw)
        onChange(raw === '' || !Number.isFinite(parsed) ? undefined : parsed)
      }}
      placeholder={placeholder}
      step="0.01"
      type="number"
      value={value ?? ''}
    />
  )
}

export function FilterPresetPills<T extends string>({ options, selectedId, onSelect }: { options: ReadonlyArray<{ id: T; label: string }>; selectedId?: T; onSelect: (id: T) => void }) {
  return (
    <div className="flex flex-wrap gap-1.5 px-1 pt-2">
      {options.map((option) => (
        <Button aria-pressed={option.id === selectedId} key={option.id} onClick={() => onSelect(option.id)} pressed={option.id === selectedId} size="xs" variant="secondary">
          {option.label}
        </Button>
      ))}
    </div>
  )
}

export function FilterRadioRow<T extends string>({ ariaLabel, layout = 'row', options, selectedId, onSelect }: { ariaLabel: string; layout?: 'row' | 'list'; options: ReadonlyArray<{ id: T; label: string }>; selectedId: T; onSelect: (id: T) => void }) {
  const name = useId()
  return (
    <fieldset aria-label={ariaLabel} className={layout === 'row' ? 'mt-2 flex flex-wrap gap-x-4 gap-y-1 border-t border-border-strong px-1 pt-2' : undefined}>
      {options.map((option) => {
        const selected = option.id === selectedId
        return (
          <label
            className={clsx(
              'flex cursor-pointer items-center gap-2 text-[13px]',
              layout === 'row' ? 'h-7' : 'h-8 rounded-[5px] px-2',
              selected ? 'text-text-1' : 'text-text-2',
              layout === 'list' && (selected ? 'bg-border-strong' : 'hover:bg-hover'),
            )}
            key={option.id}
          >
            <input checked={selected} className={clsx(radioClass, 'h-3.5 w-3.5')} name={name} onChange={() => onSelect(option.id)} type="radio" value={option.id} />
            {option.label}
          </label>
        )
      })}
    </fieldset>
  )
}
