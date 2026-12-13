import clsx from 'clsx'
import type { ReactNode } from 'react'
import type { RuleSplitValueLine } from '../../utils/ruleSplit'
import type { FieldVariant } from '../common/FormControls'
import { TextField } from '../common/FormControls'
import { SegmentedControl } from '../common/SegmentedControl'
import type { RuleFormFieldsState, RuleMode } from './useRuleFormFields'

const MODE_OPTIONS: ReadonlyArray<{ label: ReactNode; value: RuleMode }> = [{ label: <span className="whitespace-nowrap">Set category</span>, value: 'category' }, { label: 'Split', value: 'split' }]
const ALLOCATION_OPTIONS: ReadonlyArray<{ ariaLabel: string; label: string; value: RuleSplitValueLine['allocation'] }> = [
  { ariaLabel: 'Percent of the amount', label: '%', value: 'PERCENT' },
  { ariaLabel: 'Fixed amount', label: '$', value: 'FIXED' },
]

export function RuleModeControl({ fields }: { fields: Pick<RuleFormFieldsState, 'mode' | 'setMode'> }) {
  return <SegmentedControl ariaLabel="How this rule categorizes" onChange={fields.setMode} options={MODE_OPTIONS} value={fields.mode} />
}

const NO_SPINNER_CLASS = '[appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none'

export function RuleSplitValueField({ line, name, onChange, variant = 'default' }: {
  line: RuleSplitValueLine
  name: string
  onChange: (changes: Pick<RuleSplitValueLine, 'allocation'> | Pick<RuleSplitValueLine, 'value'>) => void
  variant?: Extract<FieldVariant, 'default' | 'sheet'>
}) {
  const percent = line.allocation === 'PERCENT'
  return (
    <div className="flex items-end gap-1">
      <TextField className="min-w-0 flex-1" controlClassName={clsx('text-right tabular-nums', variant === 'default' && NO_SPINNER_CLASS)} hideLabel inputMode="decimal" label={`${percent ? 'Percent' : 'Amount'} for ${name}`} onChange={(value) => onChange({ value })} placeholder={percent ? '0' : '0.00'} step="any" type="number" value={line.value} variant={variant} />
      <SegmentedControl ariaLabel="Amount type" onChange={(allocation) => onChange({ allocation })} options={ALLOCATION_OPTIONS} size={variant === 'sheet' ? 'lg' : 'md'} value={line.allocation} />
    </div>
  )
}

export function OptionsIndicator({ active, children, className }: { active: boolean; children: ReactNode; className?: string }) {
  return (
    <span className={`relative inline-flex ${className ?? ''}`}>
      {children}
      {active ? <span aria-hidden data-testid="options-dot" className="absolute -right-0.5 -top-0.5 h-1.5 w-1.5 rounded-full bg-accent" /> : null}
    </span>
  )
}
